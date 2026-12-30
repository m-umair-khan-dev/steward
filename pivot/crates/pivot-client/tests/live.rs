// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! PV2: pivot-client against a real `pivot-app --service`. Runs only when
//! `PIVOT_APP` names the binary and a session bus is there (`make dbus-test`
//! sets both up); otherwise each test returns at once.

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

use pivot_client::{Error, Hints, Input, JobState, OperationId, Pivot, Target};

struct Service {
    child: Child,
    dir: PathBuf,
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// One service for one test; tests in this file run one at a time.
fn service(name: &str) -> Option<Service> {
    let app = std::env::var_os("PIVOT_APP")?;
    std::env::var_os("DBUS_SESSION_BUS_ADDRESS")?;
    let dir = std::env::temp_dir().join(format!("pivot-client-{name}-{}", std::process::id()));
    for sub in ["config", "cache", "files", "out"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    let child = Command::new(app)
        .arg("--service")
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .env("PIVOT_SAY_READY", "1")
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut service = Service { child, dir };
    // Wait for the name: pivot-app says so on stdout (a blocking read, no
    // polling). If it ends first the read ends too, and the test fails.
    let out = service.child.stdout.take().unwrap();
    let mut line = String::new();
    std::io::BufReader::new(out).read_line(&mut line).unwrap();
    assert_eq!(line.trim(), "pivot-app: ready", "pivot-app did not start");
    Some(service)
}

/// A tiny valid PNG.
fn png(path: &Path) {
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for &b in data {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xedb8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend(data);
        out.extend(&body);
        out.extend(crc(&body).to_be_bytes());
    }
    // 1×1 RGB, stored (uncompressed) deflate block.
    let raw = [0u8, 200, 80, 40];
    let mut z = vec![0x78, 0x01, 0x01, 4, 0, !4u8, 0xff];
    z.extend(raw);
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + u32::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend(1u32.to_be_bytes());
    ihdr.extend(1u32.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    std::fs::write(path, out).unwrap();
}

#[test]
fn pv2_20_the_client_reads_what_pivot_serves() {
    let Some(s) = service("read") else { return };
    zbus::block_on(async {
        let pivot = Pivot::connect(Target::Default).await.unwrap();
        // 2: Wheel, Tools and Read (PX-T03).
        assert_eq!(pivot.version().await.unwrap(), 2);
        assert_eq!(pivot.host().await.unwrap(), "standalone");
        pivot.require(1).await.unwrap();
        assert!(matches!(
            pivot.require(9).await,
            Err(Error::TooOld { have: 2, need: 9 })
        ));
        // The mirrors parse the real documents.
        let caps = pivot.capabilities(None).await.unwrap();
        assert!(caps.types.iter().any(|t| t.mime == "image/png"));
        let look = pivot.appearance().await.unwrap();
        assert!(look.color("accent").is_some_and(|c| c.starts_with('#')));

        let picture = s.dir.join("files/red.png");
        png(&picture);
        let ops = pivot
            .operations_for(&[Input::Path(picture.clone())])
            .await
            .unwrap();
        assert!(ops.iter().any(|o| o.id.0 == "convert:image/jpeg"));
    });
}

#[test]
fn pv2_21_the_client_runs_a_job_to_the_end() {
    let Some(s) = service("run") else { return };
    zbus::block_on(async {
        let pivot = Pivot::connect(Target::Default).await.unwrap();
        let picture = s.dir.join("files/red.png");
        png(&picture);
        let hints = Hints {
            output_folder: Some(s.dir.join("out")),
            ..Hints::default()
        };
        let job = pivot
            .run(
                &OperationId("convert:image/jpeg".into()),
                vec![Input::Path(picture)],
                hints,
            )
            .await
            .unwrap();
        let result = job.finished().await.unwrap();
        assert_eq!(result.state, JobState::Done, "{result:?}");
        assert!(s.dir.join("out/red.jpg").exists());
    });
}

#[test]
fn pv2_22_descriptors_go_through_run_fds() {
    let Some(s) = service("fds") else { return };
    zbus::block_on(async {
        let pivot = Pivot::connect(Target::Default).await.unwrap();
        let picture = s.dir.join("files/red.png");
        png(&picture);
        let input = std::fs::File::open(&picture).unwrap();
        let out = std::fs::File::open(s.dir.join("out")).unwrap();
        let hints = Hints {
            output_fd: Some(out.into()),
            ..Hints::default()
        };
        let job = pivot
            .run(
                &OperationId("convert:image/webp".into()),
                vec![Input::Fd {
                    fd: input.into(),
                    name: "beach.png".into(),
                }],
                hints,
            )
            .await
            .unwrap();
        let result = job.finished().await.unwrap();
        assert_eq!(result.state, JobState::Done, "{result:?}");
        assert!(s.dir.join("out/beach.webp").exists());
    });
}

#[test]
fn pv2_23_refusals_arrive_as_typed_errors() {
    let Some(s) = service("errors") else { return };
    zbus::block_on(async {
        let pivot = Pivot::connect(Target::Default).await.unwrap();
        let picture = s.dir.join("files/red.png");
        png(&picture);
        let e = pivot
            .run(
                &OperationId("convert:audio/mpeg".into()),
                vec![Input::Path(picture.clone())],
                Hints::default(),
            )
            .await
            .err()
            .unwrap();
        assert!(matches!(e, Error::NotSupported(_)), "{e:?}");
        let e = pivot
            .run(
                &OperationId("mp3".into()),
                vec![Input::Path(picture)],
                Hints::default(),
            )
            .await
            .err()
            .unwrap();
        assert!(matches!(e, Error::UnknownOperation(_)), "{e:?}");
    });
}
