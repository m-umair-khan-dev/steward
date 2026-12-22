# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""A stand-in for Microsoft's sign-in and Graph (ADR 0017, plan §7).

No real Microsoft account is ever used in tests. `FakeGraph()` serves, on
127.0.0.1, the parts of `login.microsoftonline.com` and
`graph.microsoft.com/v1.0` the OneDrive client uses, over one in-memory
drive:

- sign-in: /authorize (redirects back with a code), /token (codes and
  refresh tokens; PKCE is checked);
- /me, /me/drive, /drives/{d}, /drives/{d}/root, change lists
  (/root/delta with a position), items, children, content (a redirect to a
  pre-authenticated address, as Graph does), simple uploads, upload
  sessions with ranges, moves and renames, deletes, links, permissions,
  versions, previews, search, Shared with me, followed sites;
- faults on request: throttling (429 with Retry-After), an expired token
  (401 once), an expired change position (410), a dropped upload.

Tests drive it directly: `put()` and `delete()` change the drive as another
device would; `files()` reads it back.
"""

from __future__ import annotations

import base64
import functools
import hashlib
import json
import operator
import secrets
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

DRIVE = "fake-drive-1"
ROOT = "root-id"


def quickxor(data: bytes) -> str:
    """OneDrive's quickXorHash (as crates/cloud/src/quickxor.rs)."""
    acc = 0
    mask = (1 << 160) - 1
    for k in range(min(160, len(data))):
        x = functools.reduce(operator.xor, data[k::160], 0)
        shifted = x << ((k * 11) % 160)
        acc ^= (shifted & mask) | (shifted >> 160)
    out = bytearray(acc.to_bytes(20, "little"))
    for i, b in enumerate(len(data).to_bytes(8, "little")):
        out[12 + i] ^= b
    return base64.b64encode(bytes(out)).decode()


def iso(seconds: float) -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(seconds))


class Item:
    def __init__(self, id: str, name: str, parent: str | None, folder: bool,
                 content: bytes = b"", mtime: float | None = None) -> None:
        self.id, self.name, self.parent, self.folder = id, name, parent, folder
        self.content = content
        self.mtime = mtime or time.time()
        self.deleted = False
        self.seq = 0
        self.etag = 0
        self.versions: list[tuple[str, bytes, float]] = []
        self.permissions: list[dict] = []
        self.locked_by: str | None = None    # "me" (the signed-in user), or who else has it


class FakeGraph:
    def __init__(self, personal: bool = True) -> None:
        self.personal = personal
        self.lock = threading.RLock()
        self.seq = 0
        self.items: dict[str, Item] = {}
        self.codes: dict[str, str] = {}      # code -> PKCE challenge
        self.refresh_tokens = {"refresh-0"}
        self.access_tokens: set[str] = set()
        self.sessions: dict[str, dict] = {}
        self.requests: list[tuple[str, str]] = []
        self.client_ids: list[str] = []   # the client id of every token request
        # Faults
        self.throttle_next = 0
        self.expire_next_token = False
        self.expire_delta = False
        self.drop_upload_after: int | None = None
        self.piece_wait = 0.0               # seconds each upload piece takes
        self.lose_next_answer = False       # an upload is saved, its answer never arrives
        self.alter = None                   # (name, content) -> content, as saved (SharePoint edits Office files)
        self.before_upload = None           # called once, as another device just before an upload
        self.history = True                 # earlier versions are kept
        self.no_locks = False               # files cannot be checked out
        self.offline = False                # no answer to anything
        root = Item(ROOT, "root", None, True)
        self.items[ROOT] = root
        self.server = ThreadingHTTPServer(("127.0.0.1", 0), self._handler())
        self.port = self.server.server_address[1]
        self.base = f"http://127.0.0.1:{self.port}"
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)

    # -- lifecycle ---------------------------------------------------------

    def start(self) -> "FakeGraph":
        self.thread.start()
        return self

    def stop(self) -> None:
        self.server.shutdown()

    @property
    def graph_base(self) -> str:
        return self.base + "/v1.0"

    @property
    def login_base(self) -> str:
        return self.base + "/login"

    def env(self) -> dict[str, str]:
        return {
            "STEWARD_GRAPH_BASE": self.graph_base,
            "STEWARD_LOGIN_BASE": self.login_base,
            "STEWARD_ONEDRIVE_CLIENT_ID": "fake-client",
            "STEWARD_CLOUD_POLL_SECS": "2",
        }

    # -- the drive, as another device changes it ---------------------------

    def _touch(self, item: Item) -> None:
        self.seq += 1
        item.seq = self.seq
        item.etag += 1

    def _child(self, parent: str, name: str) -> Item | None:
        for it in self.items.values():
            if it.parent == parent and it.name == name and not it.deleted:
                return it
        return None

    def _ensure_path(self, path: str) -> str:
        parent = ROOT
        for part in [p for p in path.split("/") if p]:
            found = self._child(parent, part)
            if found is None:
                found = Item(secrets.token_hex(6), part, parent, True)
                self.items[found.id] = found
                self._touch(found)
            parent = found.id
        return parent

    def put(self, path: str, content: bytes | str | None = None, mtime: float | None = None) -> str:
        """Creates or replaces a file (or a folder when content is None)."""
        with self.lock:
            if isinstance(content, str):
                content = content.encode()
            parent_path, _, name = path.rpartition("/")
            parent = self._ensure_path(parent_path)
            item = self._child(parent, name)
            if item is None:
                item = Item(secrets.token_hex(6), name, parent, content is None, content or b"", mtime)
                self.items[item.id] = item
            elif content is not None:
                assert item.locked_by != "me", "checked out: nobody else can change it"
                self._keep(item)
                item.content = content
                item.mtime = mtime or time.time()
            self._touch(item)
            return item.id

    def in_use(self, path: str, by: str | None = "Sara") -> None:
        """Someone else opens the file in Word (or closes it: by=None)."""
        with self.lock:
            self.find(path).locked_by = by

    def lock_of(self, path: str) -> str | None:
        return self.find(path).locked_by

    def versions(self, path: str) -> list[bytes]:
        """The contents of a file's versions, the oldest first."""
        with self.lock:
            item = self.find(path)
            return [c for _, c, _ in item.versions] + [item.content]

    def _keep(self, item: Item) -> None:
        if self.history:
            item.versions.append((f"{len(item.versions) + 1}.0", item.content, item.mtime))

    def delete(self, path: str) -> None:
        with self.lock:
            item = self.find(path)
            assert item, path
            for it in self._tree(item):
                it.deleted = True
                self._touch(it)

    def move(self, path: str, to: str) -> None:
        with self.lock:
            item = self.find(path)
            parent_path, _, name = to.rpartition("/")
            item.parent = self._ensure_path(parent_path)
            item.name = name
            self._touch(item)

    def _tree(self, item: Item) -> list[Item]:
        out = [item]
        for it in list(self.items.values()):
            if it.parent == item.id and not it.deleted:
                out.extend(self._tree(it))
        return out

    def path_of(self, item: Item) -> str:
        parts = []
        while item.id != ROOT:
            parts.append(item.name)
            item = self.items[item.parent]
        return "/".join(reversed(parts))

    def find(self, path: str) -> Item | None:
        with self.lock:
            for it in self.items.values():
                if it.id != ROOT and not it.deleted and self.path_of(it) == path:
                    return it
        return None

    def files(self) -> dict[str, bytes | None]:
        """Every live item: path -> content (None for folders)."""
        with self.lock:
            return {self.path_of(it): (None if it.folder else it.content)
                    for it in self.items.values() if it.id != ROOT and not it.deleted}

    def calls(self, prefix: str = "") -> list[tuple[str, str]]:
        return [c for c in self.requests if c[1].startswith(prefix)]

    # -- JSON shapes -------------------------------------------------------

    def describe(self, item: Item) -> dict:
        if item.deleted:
            return {"id": item.id, "deleted": {}, "parentReference": {"id": item.parent, "driveId": DRIVE}}
        out = {
            "id": item.id, "name": item.name, "eTag": f'"{item.id}-{item.etag}"', "cTag": f'"c{item.id}-{item.etag}"',
            "size": len(item.content), "lastModifiedDateTime": iso(item.mtime),
            "fileSystemInfo": {"lastModifiedDateTime": iso(item.mtime)},
            "webUrl": f"https://onedrive.example/{item.id}",
        }
        if item.id == ROOT:
            out["root"] = {}
            out["folder"] = {"childCount": 0}
        else:
            out["parentReference"] = {"id": item.parent, "driveId": DRIVE}
        if item.folder:
            out["folder"] = {"childCount": sum(1 for i in self.items.values() if i.parent == item.id and not i.deleted)}
        else:
            out["file"] = {"mimeType": "application/octet-stream", "hashes": {"quickXorHash": quickxor(item.content)}}
        if item.permissions:
            out["shared"] = {}
        return out

    # -- HTTP --------------------------------------------------------------

    def _handler(self):
        graph = self

        class Handler(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *args):  # quiet
                pass

            def _body(self) -> bytes:
                n = int(self.headers.get("Content-Length") or 0)
                return self.rfile.read(n) if n else b""

            def _send(self, code: int, body=None, headers: dict | None = None) -> None:
                data = b""
                if isinstance(body, (dict, list)):
                    data = json.dumps(body).encode()
                elif isinstance(body, bytes):
                    data = body
                elif isinstance(body, str):
                    data = body.encode()
                self.send_response(code)
                if isinstance(body, (dict, list)):
                    self.send_header("Content-Type", "application/json")
                for k, v in (headers or {}).items():
                    self.send_header(k, v)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

            def _error(self, code: int, message: str, headers: dict | None = None) -> None:
                self._send(code, {"error": {"code": str(code), "message": message}}, headers)

            def _authorised(self) -> bool:
                auth = self.headers.get("Authorization", "")
                token = auth.removeprefix("Bearer ")
                with graph.lock:
                    if graph.expire_next_token and token in graph.access_tokens:
                        graph.expire_next_token = False
                        graph.access_tokens.discard(token)
                        return False
                    return token in graph.access_tokens

            def do_GET(self):
                self._route("GET")

            def do_POST(self):
                self._route("POST")

            def do_PUT(self):
                self._route("PUT")

            def do_PATCH(self):
                self._route("PATCH")

            def do_DELETE(self):
                self._route("DELETE")

            def _route(self, method: str) -> None:
                url = urllib.parse.urlsplit(self.path)
                path, query = url.path, urllib.parse.parse_qs(url.query)
                graph.requests.append((method, path))
                body = self._body()
                with graph.lock:
                    try:
                        self._dispatch(method, path, query, body)
                    except KeyError as missing:
                        self._error(404, f"not found: {missing}")

            def _dispatch(self, method, path, query, body):
                g = graph
                # --- sign-in ---------------------------------------------------
                if path == "/login/authorize":
                    code = secrets.token_hex(8)
                    g.codes[code] = query["code_challenge"][0]
                    back = query["redirect_uri"][0] + "/?" + urllib.parse.urlencode(
                        {"code": code, "state": query["state"][0]})
                    return self._send(302, b"", {"Location": back})
                if path == "/login/token":
                    form = urllib.parse.parse_qs(body.decode())
                    grant = form.get("grant_type", [""])[0]
                    g.client_ids.append(form.get("client_id", [""])[0])
                    if grant == "authorization_code":
                        code = form["code"][0]
                        challenge = g.codes.pop(code, None)
                        verifier = form.get("code_verifier", [""])[0]
                        expected = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).rstrip(b"=").decode()
                        if challenge is None or challenge != expected:
                            return self._send(400, {"error": "invalid_grant", "error_description": "bad code or verifier"})
                    elif grant == "refresh_token":
                        if form["refresh_token"][0] not in g.refresh_tokens:
                            return self._send(400, {"error": "invalid_grant", "error_description": "signed out"})
                    else:
                        return self._send(400, {"error": "unsupported_grant_type"})
                    access, refresh = "a-" + secrets.token_hex(8), "r-" + secrets.token_hex(8)
                    g.access_tokens.add(access)
                    g.refresh_tokens.add(refresh)
                    return self._send(200, {"access_token": access, "refresh_token": refresh, "expires_in": 3600,
                                            "token_type": "Bearer"})
                # --- pre-authenticated addresses (no token) --------------------
                if path.startswith("/download/"):
                    item = g.items[path.split("/")[2]]
                    data = item.content
                    rng = self.headers.get("Range")
                    if rng:
                        a, b = rng.removeprefix("bytes=").split("-")
                        data = data[int(a): int(b) + 1]
                        return self._send(206, data)
                    return self._send(200, data)
                if path.startswith("/upload/"):
                    return self._upload_piece(method, path.split("/")[2], body)
                if path.startswith("/thumb/"):
                    return self._send(200, b"\xff\xd8\xff\xe0fakejpeg", {"Content-Type": "image/jpeg"})
                # --- Graph -------------------------------------------------------
                if not path.startswith("/v1.0/"):
                    return self._error(404, "unknown")
                if g.offline:
                    self.close_connection = True
                    return None
                if g.throttle_next > 0:
                    g.throttle_next -= 1
                    return self._error(429, "slow down", {"Retry-After": "1"})
                if not self._authorised():
                    return self._error(401, "the access token expired")
                p = path.removeprefix("/v1.0")
                if p == "/me":
                    return self._send(200, {"id": "fake-user", "displayName": "Test User", "mail": "test@example.com"})
                if p == "/me/drive" or p == f"/drives/{DRIVE}":
                    return self._send(200, {"id": DRIVE, "driveType": "personal" if g.personal else "business",
                                            "quota": {"used": 1024 ** 3, "total": 5 * 1024 ** 3}})
                if p == "/organization":
                    return self._send(200, {"value": [{"displayName": "Contoso"}]})
                if p == "/me/drive/sharedWithMe":
                    return self._send(200, {"value": [{"id": "shared-1", "name": "Team Plans", "folder": {},
                                                        "remoteItem": {"id": "remote-1", "parentReference": {"driveId": "other-drive"}}}]})
                if p == "/me/followedSites":
                    return self._send(200, {"value": [{"id": "site-1", "displayName": "Marketing"}]})
                if p == "/sites/site-1/drives":
                    return self._send(200, {"value": [{"id": "lib-1", "name": "Documents", "webUrl": "https://sp.example/lib"}]})
                prefix = f"/drives/{DRIVE}"
                if not p.startswith(prefix):
                    return self._error(404, "unknown drive")
                p = p.removeprefix(prefix)
                if p == "/root" and method == "GET":
                    return self._send(200, g.describe(g.items[ROOT]))
                if p == "/root/delta":
                    return self._delta(query)
                if p.startswith("/root/search"):
                    text = urllib.parse.unquote(p.split("q='", 1)[1].rsplit("'", 1)[0]).lower()
                    hits = [g.describe(i) for i in g.items.values()
                            if i.id != ROOT and not i.deleted and text in i.name.lower()]
                    return self._send(200, {"value": hits})
                if p == "/root/children" and method == "POST":
                    data = json.loads(body)
                    item = Item(secrets.token_hex(6), data["name"], ROOT, True)
                    g.items[item.id] = item
                    g._touch(item)
                    return self._send(201, g.describe(item))
                parts = p.strip("/").split("/")
                if parts[0] != "items":
                    return self._error(404, "unknown")
                item_ref = parts[1]
                rest = parts[2:]
                # :/name:/content and :/name:/createUploadSession
                if ":" in item_ref or (rest and rest[0].startswith(":")):
                    raw = urllib.parse.unquote(p.split("/items/", 1)[1])
                    parent_id, name, action = (raw.split(":/") + [""])[:3]
                    return self._by_name(method, parent_id, name, action.strip("/"), body, query)
                item = g.items[item_ref]
                if item.deleted:
                    return self._error(404, "deleted")
                if method != "GET" and item.locked_by not in (None, "me") and rest[:1] != ["createLink"]:
                    return self._error(423, "the resource is locked")
                if rest in (["checkout"], ["checkin"], ["discardCheckout"]):
                    if g.no_locks:
                        return self._error(400, "not supported")
                    if rest == ["checkout"]:
                        item.locked_by = "me"
                    elif item.locked_by != "me":
                        return self._error(400, "not checked out")
                    else:
                        item.locked_by = None
                    g._touch(item)
                    return self._send(204)
                if rest == ["content"] and method == "PUT":
                    return self._put(item.parent, item.name, item, body, query)
                if rest == ["createUploadSession"]:
                    return self._session(item.parent, item.name, item)
                if not rest:
                    if method == "GET":
                        return self._send(200, g.describe(item))
                    if method == "PATCH":
                        data = json.loads(body or b"{}")
                        if "If-Match" in self.headers and self.headers["If-Match"] != g.describe(item)["eTag"]:
                            return self._error(412, "changed")
                        if "name" in data:
                            item.name = data["name"]
                        if "parentReference" in data:
                            item.parent = data["parentReference"]["id"]
                        if "fileSystemInfo" in data:
                            item.mtime = time.mktime(time.strptime(data["fileSystemInfo"]["lastModifiedDateTime"],
                                                                   "%Y-%m-%dT%H:%M:%SZ")) - time.timezone
                        g._touch(item)
                        return self._send(200, g.describe(item))
                    if method == "DELETE":
                        if "If-Match" in self.headers and self.headers["If-Match"] != g.describe(item)["eTag"]:
                            return self._error(412, "changed")
                        for it in g._tree(item):
                            it.deleted = True
                            g._touch(it)
                        return self._send(204)
                if rest == ["children"] and method == "GET":
                    kids = [g.describe(i) for i in g.items.values() if i.parent == item.id and not i.deleted]
                    return self._send(200, {"value": kids})
                if rest == ["children"] and method == "POST":
                    data = json.loads(body)
                    if g._child(item.id, data["name"]):
                        return self._error(409, "exists")
                    new = Item(secrets.token_hex(6), data["name"], item.id, True)
                    g.items[new.id] = new
                    g._touch(new)
                    return self._send(201, g.describe(new))
                if rest == ["content"]:
                    return self._send(302, b"", {"Location": f"{g.base}/download/{item.id}"})
                if rest == ["createLink"]:
                    data = json.loads(body)
                    perm = {"id": secrets.token_hex(4), "roles": ["write" if data["type"] == "edit" else "read"],
                            "link": {"type": data["type"], "scope": data["scope"],
                                     "webUrl": f"https://1drv.example/{item.id}/{data['type']}"}}
                    item.permissions.append(perm)
                    return self._send(201, perm)
                if rest == ["invite"]:
                    data = json.loads(body)
                    for r in data["recipients"]:
                        item.permissions.append({"id": secrets.token_hex(4), "roles": data["roles"],
                                                 "grantedToV2": {"user": {"email": r["email"], "displayName": r["email"]}}})
                    return self._send(200, {"value": []})
                if rest == ["permissions"]:
                    return self._send(200, {"value": item.permissions})
                if len(rest) == 2 and rest[0] == "permissions" and method == "DELETE":
                    item.permissions = [x for x in item.permissions if x["id"] != rest[1]]
                    return self._send(204)
                if rest == ["versions"]:
                    current = [{"id": f"{len(item.versions) + 1}.0", "size": len(item.content), "lastModifiedDateTime": iso(item.mtime)}]
                    older = [{"id": v, "size": len(c), "lastModifiedDateTime": iso(t)} for v, c, t in reversed(item.versions)]
                    return self._send(200, {"value": current + older})
                if len(rest) == 3 and rest[0] == "versions" and rest[2] == "restoreVersion":
                    for v, c, t in item.versions:
                        if v == rest[1]:
                            g._keep(item)
                            item.content, item.mtime = c, time.time()
                            g._touch(item)
                            return self._send(204)
                    return self._error(404, "no such version")
                if len(rest) == 3 and rest[0] == "versions" and rest[2] == "content":
                    for v, c, t in item.versions:
                        if v == rest[1]:
                            return self._send(200, c)
                    return self._error(404, "no such version")
                if rest[:2] == ["thumbnails", "0"]:
                    return self._send(200, {"url": f"{g.base}/thumb/{item.id}"})
                return self._error(404, "unknown")

            def _delta(self, query):
                g = graph
                if g.expire_delta and "token" in query:
                    g.expire_delta = False
                    return self._error(410, "resync required")
                since = int(query.get("token", ["0"])[0])
                changed = sorted((i for i in g.items.values() if i.seq > since or (since == 0 and i.id == ROOT)),
                                 key=lambda i: i.seq)
                if since == 0:
                    changed = [i for i in changed if not i.deleted]
                link = f"{g.graph_base}/drives/{DRIVE}/root/delta?token={g.seq}"
                return self._send(200, {"value": [g.describe(i) for i in changed], "@odata.deltaLink": link})

            def _by_name(self, method, parent_id, name, action, body, query):
                existing = graph._child(parent_id, name)
                if action == "content" and method == "PUT":
                    return self._put(parent_id, name, existing, body, query)
                if action == "createUploadSession":
                    return self._session(parent_id, name, existing, json.loads(body or b"{}"))
                if not action and method == "GET":
                    return self._send(200, graph.describe(existing)) if existing else self._error(404, "no such item")
                return self._error(404, "unknown")

            def _refused(self, existing, behaviour) -> bool:
                """A stale version (412) or a name already taken (409), answered."""
                g = graph
                match = self.headers.get("If-Match")
                if match and (existing is None or match != g.describe(existing)["eTag"]):
                    self._error(412, "changed")
                elif existing and behaviour == "fail":
                    self._error(409, "the name is taken")
                else:
                    return False
                return True

            def _elsewhere(self) -> None:
                """The other device, at the worst moment."""
                act, graph.before_upload = graph.before_upload, None
                if act:
                    act()

            def _put(self, parent_id, name, existing, body, query):
                g = graph
                self._elsewhere()
                existing = existing or g._child(parent_id, name)
                if self._refused(existing, query.get("@microsoft.graph.conflictBehavior", ["replace"])[0]):
                    return None
                return self._store(parent_id, name, existing, body)

            def _store(self, parent_id, name, existing, body):
                g = graph
                if g.alter:
                    body = g.alter(name, body)
                item = existing
                if existing:
                    g._keep(existing)
                    existing.content = body
                    existing.mtime = time.time()
                else:
                    item = Item(secrets.token_hex(6), name, parent_id, False, body)
                    g.items[item.id] = item
                g._touch(item)
                if g.lose_next_answer:
                    g.lose_next_answer = False
                    self.close_connection = True
                    return None
                return self._send(201, g.describe(item))

            def _session(self, parent_id, name, existing, data=None):
                g = graph
                behaviour = (data or {}).get("item", {}).get("@microsoft.graph.conflictBehavior", "fail")
                if self._refused(existing, behaviour if data is not None else "replace"):
                    return None
                sid = secrets.token_hex(8)
                g.sessions[sid] = {"parent": parent_id, "name": name, "data": bytearray(), "pieces": 0,
                                   "item": existing.id if existing else None,
                                   "etag": self.headers.get("If-Match")}
                return self._send(200, {"uploadUrl": f"{g.base}/upload/{sid}"})

            def _upload_piece(self, method, sid, body):
                g = graph
                session = g.sessions.get(sid)
                if session is None:
                    return self._error(404, "the upload session expired")
                if method == "GET":
                    return self._send(200, {"nextExpectedRanges": [f"{len(session['data'])}-"]})
                if method == "DELETE":
                    del g.sessions[sid]
                    return self._send(204)
                rng = self.headers["Content-Range"].removeprefix("bytes ")
                span, total = rng.split("/")
                first, last = (int(x) for x in span.split("-"))
                if first != len(session["data"]):
                    return self._error(416, "out of order")
                if g.drop_upload_after is not None and session["pieces"] >= g.drop_upload_after:
                    g.drop_upload_after = None
                    self.close_connection = True
                    return  # the connection drops mid-upload
                if g.piece_wait:
                    g.lock.release()  # other requests go on meanwhile
                    try:
                        time.sleep(g.piece_wait)
                    finally:
                        g.lock.acquire()
                session["data"].extend(body)
                session["pieces"] += 1
                if last + 1 < int(total):
                    return self._send(202, {"nextExpectedRanges": [f"{last + 1}-"]})
                self._elsewhere()
                del g.sessions[sid]
                if session["item"]:
                    existing = g.items[session["item"]]
                    if session["etag"] and session["etag"] != g.describe(existing)["eTag"]:
                        return self._error(412, "changed")
                else:
                    existing = g._child(session["parent"], session["name"])
                    if existing:
                        return self._error(409, "the name is taken")
                return self._store(session["parent"], session["name"], existing, bytes(session["data"]))

        return Handler


def plant_account(home, graph: FakeGraph, mode: str = "full-sync", root: str = "OneDrive",
                  settings: dict | None = None, kind: str = "personal") -> None:
    """A signed-in account in the fixture home, as after sign-in and setup:
    the settings file, and the refresh token in the test token file (never
    the keyring)."""
    config_dir = home.path / ".config" / "steward"
    config_dir.mkdir(parents=True, exist_ok=True)
    (home.path / root).mkdir(exist_ok=True)
    account = {"id": "fake-user", "kind": kind, "name": "OneDrive - Personal", "email": "test@example.com",
               "driveId": DRIVE, "root": str(home.path / root), "mode": mode, "selected": [], "backupFolders": False}
    (config_dir / "cloud.json").write_text(json.dumps({"accounts": [account], "settings": settings or {}}))
    tokens = home.path / ".local" / "share" / "steward-test-tokens.json"
    tokens.parent.mkdir(parents=True, exist_ok=True)
    tokens.write_text(json.dumps({"fake-user": "refresh-0"}))


def cloud_env(home, graph: FakeGraph) -> dict[str, str]:
    return graph.env() | {
        "STEWARD_CLOUD_SECRETS_FILE": str(home.path / ".local" / "share" / "steward-test-tokens.json"),
        # Holds the name of the point where the daemon is to die, once.
        "STEWARD_CLOUD_CRASH_FILE": str(home.path / ".local" / "share" / "steward-test-crash"),
    }
