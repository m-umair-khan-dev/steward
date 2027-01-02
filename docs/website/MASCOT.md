# The Steward: the website's mascot

This is the full guide to the Steward character: who it is, where it
appears, how it behaves, how it is built and tested, and the rules for
changing it. Read it before you touch any mascot file. It is written for
people and for AI coding agents alike.

## 1. Ground rules

These are the owner's decisions. Do not change them without asking.

1. **Website only.** The Steward lives on the website (`site/`) and never
   goes into the Steward app: no QML, no app icons, no app screens
   (owner, 2026-12-22).
2. **Only where it helps.** Each appearance has a job: it points to the
   next step, celebrates something the visitor did, keeps them company
   on the homepage, or (on the Inside page) shows what a section is about
   by doing it (owner, 2026-12-27), or (on the Try page) guides the
   demo's tour (owner, 2026-12-28). No mascot in the guide, on the reviews
   page, in menus or as decoration on other pages.
3. **Never in the way.** It never covers text, buttons or links, and it
   never takes clicks (`pointer-events: none`). On the homepage it is
   behind the page content.
4. **Calm, not childish.** Expressive, but short and polite. Short bursts
   of motion, then calm.
5. **Motion off means still.** With reduced motion (the system setting or
   the site's pause button) it stands still in a sensible pose and nothing
   moves.
6. **Our own artwork.** It is drawn in SVG by hand from the app icon. No
   copied characters, images or emoji. AGENTS.md rule 12 applies.
7. **One character.** The same shape, colours and parts in every pose, so
   it is always recognisable.

## 2. Who it is

The Steward is the app icon come to life: a butler who keeps your files in
order.

- **Body:** the folder from the app icon, with its three sorted layers on
  top in the icon's colours: aubergine `#77216f`, orange `#e95420` and
  amber `#f6a31b`.
- **Face:** the cream front of the folder, with eyes (with a small white
  shine), soft brows, cheeks and a smile.
- **Butler touches:** an aubergine bow tie and white gloves.
- **Homepage extras:** small aubergine shoes (`.m-feet`), so it can walk
  and sit.

Personality: helpful, tidy, a little shy, quietly pleased when things go
well. It notices visitors, gets caught out, hides, then comes out to help.
It is never loud and never in the way.

## 3. Files

| File | What it holds |
|---|---|
| `site/src/components/Mascot.astro` | The drawing. One SVG per pose, with shared parts and pose extras |
| `site/public/styles.css` | All mascot styles and animations. Search for "The Steward", `.hs-`, `.dl-cele`, `.intro-steward`, `.lost`, `.sx-empty` |
| `site/public/steward-life.js` | What every Steward does alike: still with motion off, blinking, looking at something, replaying an act or hop (`window.StewardLife`) |
| `site/public/home-steward.js` | The homepage companion's behaviour: places, acts, timing |
| `site/src/pages/index.astro` | The homepage layer and its list of stations (`data-stations`) |
| `site/src/components/Intro.astro` | The welcome screen and the Steward's six entrances |
| `site/src/layouts/Base.astro` | The news panel, where it rings the bell |
| `site/public/news.js` | Turns notifications on and starts the bell ringing |
| `site/src/pages/download.astro` | The download celebration |
| `site/src/pages/search.astro` | The "nothing found" state |
| `site/src/pages/404.astro` | The missing page |
| `site/tests/mascot.spec.ts` | Scenario E6-11: every appearance |
| `site/src/pages/inside.astro` | The Inside page and its inspector (5.8) |
| `site/src/components/LiveDemo.astro` | The Try page's demo and its guide (5.9) |
| `site/tests/inside.spec.ts` | Scenario E6-12: the Inside page and the inspector |
| `site/tests/news.spec.ts` | The bell and notifications, including the ringing Steward |
| `docs/website/WEBSITE-CHECKLIST.md` | What was asked for, and how each item was verified |

## 4. The drawing (`Mascot.astro`)

Use it as `<Mascot pose="…" class="…" />`. The poses are `inspect`, `ring`,
`deliver`, `search`, `lost` and `home`.

The SVG viewBox is about 160 × 140. Useful points: eyes at (54, 88) and
(82, 88), mouth around (68, 100), feet at (52, 124) and (84, 124), and the
centre bottom around (68, 124). Animations use these as
`transform-origin`.

Gradient ids are unique for each pose (`m-front-${pose}`,
`m-gold-${pose}`), so several Stewards can share a page. Keep it that way
when you add gradients.

### Shared parts (every pose)

| Class | Part |
|---|---|
| `.m-shadow` | The ground shadow |
| `.m-body` | Everything that moves together: folder, layers, face, arms |
| `.m-head` | The top of the folder and its layers (tilts when idle) |
| `.m-eyes` | Both eyes and their shines (blink, look, widen) |
| `.m-brows` | The brows; their shape changes with the pose |
| `.m-happy` | Closed, happy eyes (hidden unless shown) |
| `.m-smile` | The mouth |
| `.m-tie` | The bow tie |
| `.m-glove` | The gloves |
| `.m-arm-rest` | The resting arm |

### Pose extras

| Pose | Used for | Extras |
|---|---|---|
| `ring` | News panel, notifications on | A handbell in the raised glove |
| `deliver` | Download celebration | A parcel with an aubergine ribbon held in both gloves, and speed lines (`.m-speed`, `.m-parcel`) |
| `search` | Search found nothing | A magnifying glass over the right eye (`.m-glass`) |
| `lost` | 404 page | The orange layer is missing, drawn as a dashed outline (`.m-missing`), with a question mark (`.m-ask`) and both arms raised |
| `inspect` | The Inside page | One tool at a time in the right glove, chosen by `data-tool` on the wrapper: `.t-focus` (a focus ring held like a frame), `.t-watch` (a stopwatch, hand `.t-hand`), `.t-lens` (a lens), `.t-lock` (a padlock), `.t-clip` (a clipboard with ticks `.t-tick`), `.t-point` (points, `.m-finger`) |
| `home` | Homepage and welcome | Shoes (`.m-feet` `.f1` `.f2`), arms for each act (`.a-rest`, `.a-wave`, `.a-point` with `.m-finger`, `.a-chin`, `.a-wand` with `.m-wand` and `.m-wand-star`), and marks (`.x-zz` sleep, `.x-think` dots, `.x-joy` sparks, `.x-alert` "!", `.x-sweat` sweat drop, `.x-magic` sparkles, `.x-tag` the JPG/PNG tag) |

## 5. Where it appears

### 5.1 Notifications (news panel)

The bell next to the light/dark switch opens the news panel. When the
visitor turns on "Notify me" **and the browser allows it**, the
`.news-cheer` box shows under the panel title. The Steward (pose `ring`)
then rings its handbell, its eyes close happily, its brows lift, and
"Notifications are on" appears. `news.js` adds the `ringing` class and
hides the box again after a few seconds.

If permission is refused, there is no celebration. With motion off it
stands still, bell in hand.

### 5.2 Download celebration (`download.astro`)

It only plays once a download has really started. The click opens the
file with `window.open(href, "_blank")`. If that returns `null`, a pop-up
blocker stopped it: the page goes to the file directly, with no
celebration.

After 700 ms (at once with motion off), the full-screen `.dl-cele` dialog
opens:

- a near-black background with a gradient in the platform's colours
  (`dl-ubuntu`, `dl-flatpak`, `dl-snap`, `dl-arch` set `--brand` and
  `--brand2`);
- confetti (`.dl-cele-bits`, 44 pieces, motion only), stars and a glow;
- the `deliver` Steward arriving, jumping and breathing;
- "Ready to go! Your download has started.", the platform's logo and
  label, and the file name;
- "How to install it" (goes to that card's install steps) and "Back to
  downloads".

It is a real modal: focus moves in, Tab is trapped, and Esc, the close
button or a backdrop click closes it. Focus then returns to the download
button and page scrolling is locked while open (`html.cele-open`). It is
moved to `<body>` when it opens, so it sits above the sticky header.

### 5.3 Search found nothing (`search.astro`)

When Pagefind says "No results" and there are none, `.sx-empty` shows the
`search` Steward, "Nothing found for “…”", a line of advice and four
suggested words to try.

### 5.4 Missing page (`404.astro`)

The `lost` Steward with a missing layer, "This page isn’t in any folder",
and links home, to the guide and to search.

### 5.5 Welcome screen (`Intro.astro`)

The welcome itself (letters sorting into "Steward", the layers, the
tagline, then the fly-up into the header logo) is not changed by the
Steward. The Steward is absolutely positioned inside `.intro-stage`, so the
welcome's layout never moves. It is centred under the tagline on every
screen (owner's choice), placed against the text block, never against the
screen's edge, so it can never land on the text. Where the screen is too
short for the full size under the tagline (1366 × 768, for example),
`Intro.astro` shrinks it (`--is-w`) just enough to fit, down to 56 px.
Where it would stand on the Skip button (bottom-right; a narrow phone such
as 320 × 640), it slides left just enough (`--is-dx`), or, with no room
to slide, stays above the button. With no room below the tagline at all
(a phone on its side, 844 × 390) it stands beside the tagline (class
`beside`): on the left, away from Skip, with its walk and slide coming in
from the left; on the right (`beside-right`) only if the left has no
room. It used to sit a fixed distance from the screen's bottom, which put
it on the tagline and layers on wide, short screens. Text widths differ
between machines (GitHub's fonts set the tagline wider than a desktop
does), so all of this is measured in the browser, never assumed.

On each visit it picks one of six entrances, never the same twice running.
The last one is remembered in `localStorage` (`intro-steward`).

| `data-way` | Entrance | Acts |
|---|---|---|
| `rise` | Rises from below | waves |
| `drop` | Pops up in place with a squash-and-stretch bounce (it used to fall from above, through the text) | joy |
| `walk` | Walks in from the right, the side with no text, facing left | walk, then waves at 1.5 s |
| `slide` | Slides in from the right, facing left | points at the name |
| `think` | Fades in | thinks, then cheers at 1.5 s |
| `peek` | Peeks up, ducks, pops up | looks, then joy at 1.35 s |

It leaves with the tagline at 2.45 s. Its full width is
`clamp(88px, 14.3vw, 161px)`. The scenario checks nine screen sizes:
inside the screen, and never on the name, the layers, the tagline or Skip.
The welcome only
plays with motion on, and never for test robots unless the URL has
`?intro`.

### 5.6 The homepage companion (`home-steward.js`)

The biggest part. The Steward lives behind the homepage and keeps the
visitor company section by section.

**Layer.** `.home-steward` is moved to `<body>` before `<main>`, with
`position: absolute`, `z-index: 0`, full page width, `overflow: clip`, and
its height set to the page height. `main` has `z-index: 1`, so the page's
cards and windows are in front of it. That is how it hides behind things.
The clip stops arms or sparks at the edge from making the page scroll
sideways.

**Size.** `clamp(76px, 9.5vw, 156px)` of the window width, so it is
smaller on phones and bigger on wide screens. Set as `--hs-size`.

**Stations.** `index.astro` passes a list of stations in `data-stations`:

| Section (`at`) | Hides behind (`hide`, first match on screen) | Edge | Along | Act |
|---|---|---|---|---|
| `.hero` | the app window | top | 0.86 | wave |
| `#features` | the tour | top | 0.9 | point |
| `.spot` | the open tab's window or card | left | 0.4 | look |
| `.promises` | the second promise card | top | 0.5 | sit |
| `#pivot` | Pivot's window | top | 0.82 | magic |
| `.scifi` | the AI section | top | 0.88 | think |
| `.duo` | the FAQ | top | 0.85 | point |
| `#reviews` | the review list | top | 0.12 | joy |
| `.closing` | the closing block | top | 0.5 | wave |

- `edge` is the side of the block it hides behind. `left` and `right`
  fall back to `top` when there is no room beside the block, as on a
  phone.
- `along` is how far along that edge it stands, from 0 to 1. It faces
  left when `along` is over 0.5, so it looks towards the content.

**States** (`data-state`): `hidden` (fully behind the block), `peek` (top
of the head and eyes over the edge, about 66% showing) and `out`
(standing on the edge, about 90% showing).

**Acts** (`data-act`): `rest`, `wave`, `point`, `look`, `sit`, `think`,
`magic` (a wand swish every 2.4 s, sparkles off its tip and a JPG tag
that turns into PNG, at Pivot's section; with motion off the wand is up
and the tag says PNG), `joy`, `walk`, `sleep`, `startle` and `sneak`, plus the chase's `run`,
`grab`, `stumble`, `huff` and `tired` (5.7). CSS shows the right arm and
marks for each act.

**The entrance, on the first page load only** (`entrance()`):

1. 0 s: it is already on screen, peeking over the app window, eyes turned
   away as if busy (`peek`, `rest`).
2. 0.9 s: it notices you (`startle`). It jolts up, an orange "!" pops
   above its head, its eyes widen, its brows jump and its mouth drops to
   an "o".
3. 1.5 s: it ducks behind the window in a quarter of a second (`hidden`).
4. 2.15 s: it creeps back up over 1.2 s with darting eyes (`peek`,
   `sneak`).
5. 3.6 s: it pops out with a springy hop, a grin and sparks (`out`,
   `joy`).
6. 4.5 s: it settles into the section's act (`wave`) and its usual
   behaviour.

**Following the visitor.** An IntersectionObserver with rootMargin
`-40% 0px -40% 0px` picks the station in the middle of the screen. When it
changes, the Steward **walks** there: an even pace of about 0.32 px per ms
(between 0.7 and 2.6 s), with stepping feet and a bobbing body, facing the
way it goes, behind the page. Then it plays **peek-a-boo**:

- peek;
- look left at 0.65 s, then right at 1.15 s;
- duck at 1.7 s;
- out with joy and a hop at 2.4 s;
- the station's act at 3.3 s.

**Idle**, every 7 to 14 s, when it is not busy:
- 40%: duck and peek again a little further along;
- 30%: blink;
- 30%: a short wave (not while sitting).

**Pointer.** Its eyes follow the mouse when it comes within 420 px.

**Sleep.** After 60 s without scrolling, keys, clicks or pointer moves it
dozes off (`sleep`: closed eyes, "z z z", breathing). Any input wakes it
with a moment of joy.

**Layout changes.** On resize or reflow (tabs, reveals) it re-places
itself 120 ms later, unless it is in the middle of an act.

**Motion off.** It is placed `out` with the station's act and nothing
moves. No entrance, walking, peek-a-boo, idle acts, sleep or chase.

### 5.7 The chase: an Easter egg (`home-steward.js`)

Shake the mouse on the homepage and the Steward notices, then chases the
pointer around behind the page. It is meant as a surprise that makes
people smile, not a feature: nothing announces it.

**Trigger.** A shake is four or more sharp turns, or more than 4000 px of
movement, within one second. A turn is a reversal of a step longer than
25 px. All of these must hold:

- the pointer is a mouse (`pointerType === "mouse"` and
  `(hover: hover) and (pointer: fine)`), so touch never starts it;
- motion is on;
- the homepage Steward is placed;
- at least 90 s have passed since the last chase (`COOL`).

**What happens:**

1. **Caught out (0.55 s):** it steps out (`out`) and startles (`startle`:
   "!", wide eyes, brows up, a jolt).
2. **Run (7 s, `LENGTH`):** `html` gets the class `steward-chase`, and
   the pointer becomes a small friendly ghost (an inline SVG cursor in
   the icon's colours, hotspot 16, 14). Elements with their own cursor,
   such as links, keep it.
   - **Movement:** a `requestAnimationFrame` loop moves `.hs-move`
     straight towards the pointer, at
     `min(0.85, 0.25 + distance / 900)` px per ms. It is fast, but a
     quick hand can always escape.
   - **Running pose (`run`):** it leans in, with quick feet, a bobbing
     head, brows down and an open mouth. It faces the pointer.
   - **Close (under 0.45 × its size):** it grabs with both arms up and
     wide eyes (`grab`), and pauses 0.38 s.
   - **The pointer escapes after a grab (beyond 1.3 × its size):** half
     the time it trips (`stumble`, a forward tumble with squeezed eyes),
     half the time it huffs (`huff`, a head shake, brows down, flat
     mouth). It pauses 0.65 s either way.
   - **Every 2 to 4 s:** it trips over its own feet anyway.
   - **Bounds:** it stays inside the page width and height. Scrolling is
     taken into account, since it moves in page coordinates.
3. **Gives up:** it pants with a sweat drop (`tired`, 1.3 s) and the
   ghost cursor ends. Then it walks back to its block and plays
   peek-a-boo, as when it changes section.

If the mouse leaves the window, the chase ends at once. Sections the
visitor scrolls to during the chase become its next place, but it only
goes there after the chase.

**Why it stays harmless:**

- The layer is behind `main` (`z-index: 0`) with `pointer-events: none`,
  so clicks, links, hovers and text selection work exactly as before,
  during the chase too.
- Nothing on the page moves out of its way, and only one small
  `transform` changes per frame.
- The loop runs only during the chase, about 9 s at most, and stops when
  it ends.

**Tuning.**

| What | Where |
|---|---|
| Cooldown, length | `COOL`, `LENGTH` in `home-steward.js` |
| Shake | The turn and distance thresholds in the `pointermove` listener |
| Speed, grab and escape distances | In `step()` |
| Ghost | The `html.steward-chase` rule in `styles.css` |
| Expressions | The `[data-act="run" / "grab" / "stumble" / "huff" / "tired"]` rules |

Keep the ghost friendly: round shapes, a smile and blush, never teeth or
anything scary.

### 5.8 The inspector on the Inside page (`inside.astro`)

The Inside page (accessibility, performance, observability, privacy,
reliability, and the commands to check them) has a chapter rail on the
left. The Steward stands at its top as the page's inspector, pose
`inspect`. It is not the homepage companion: it does not walk, hide or
chase. It stays in the rail, beside the content and never over it, and
shows what each section is about by doing it.

| Section | `data-tool` | What it does |
|---|---|---|
| Accessibility | `focus` | Holds up a focus ring. Its eyes follow **keyboard** focus anywhere on the page (not clicks) and it nods when focus lands somewhere new. The line under it says "Press Tab: I’ll keep an eye on your focus." |
| Performance | `watch` | Holds a stopwatch whose hand runs while the numbers count up (`timing`). |
| Observability | `lens` | Holds a lens; while the example trace is on screen it moves the lens and its eyes along it (`reading`). |
| Privacy | `lock` | Holds a closed padlock. |
| Reliability | `clip` | Holds a clipboard whose three ticks draw in one after another. |
| Check it yourself | `point` | Points at the commands, and hops when one is copied (`cheer`). |

- The section in the middle of the screen (IntersectionObserver, margins
  −42% and −52%) picks the tool. Changing tool is a small hop (`swap`),
  and the line under it changes with the section. It blinks every 4 to 8 s.
- Below 1100 px wide the rail becomes a row of links under the header and
  the inspector is not shown: there is no room beside the content.
- **Motion off:** it holds the section's tool and nothing moves. The
  numbers, bars, trace and ticks are shown finished.
- `aria-hidden="true"` and `pointer-events: none`, like every Steward.

### 5.9 The guide on the Try page (`LiveDemo.astro`)

The Try page is a click-through of Steward's real window with a tour of
five chapters above it. The Steward stands at the end of the tour bar,
pose `home` at 60 px (52 px in the narrow layout), with the count of
screens seen in a speech bubble beside it. It is calmer than the homepage
companion: it does not walk, hide or chase, and it never stands over the
window. It uses the homepage's acts (`[data-act]` on `.ld-guide-art`) and
a smaller hop (`ld-hop`).

| What you do | What it does |
|---|---|
| The page opens | Waves once, then rests |
| A new screen | A small hop; its eyes go back to the window |
| A chapter seen to the end | `joy` |
| Every screen seen | `joy`, then a wave |
| A control the demo does not have (the toast) | `think` |
| Left alone for 4 s on a screen (the places pulse) | `point`, once per screen |
| Show me where, and each step it leads | `point` |
| Back, or Esc | `look` |
| Start again | `wave` |
| Nothing for 45 s | `sleep`; anything you do wakes it (`look`) |
| Keyboard focus moves in the demo | Its eyes follow the focus |

- It blinks every 4 to 9 s, never while the tab is hidden.
- **Motion off:** it rests and nothing changes; the bubble still counts.
- `aria-hidden="true"`: the bubble beside it (`aria-live`) says what it
  means.

## 6. Motion and accessibility

- Every animation sits inside `@media (prefers-reduced-motion:
  no-preference)` and under `.js[data-motion="on"]`. The site's pause
  button sets `data-motion="off"`.
- Every Steward is `aria-hidden="true"`. The words around it carry the
  meaning (dialog labels, headings, status text).
- Only `transform` and `opacity` animate. Nothing runs layout on every
  frame.
- **Measured cost:** on a phone-sized window slowed four times, ten
  seconds of scrolling the homepage cost about 25 to 35 ms more script,
  and the same number of frames, as without it. That is the middle of
  three runs each (scenario E6-11).

## 7. Things that went wrong before (avoid them)

- **Do not name a class `play` or `pause`.** The site already uses them
  for the motion button (`[data-motion="on"] .play { display: none }`),
  and the Steward disappeared. The bell animation class is `ringing`.
- **Stacking.** `main` has `position: relative; z-index: 1`.
  - An overlay that must cover the header (the celebration) has to move
    to `<body>`.
  - A layer that must sit behind the content (the homepage Steward) goes
    to `<body>` with `z-index: 0`.
- **Page width on phones.** Anything absolutely placed near the right
  edge can make the page scroll sideways. The homepage layer is clipped
  for this reason. The feature screenshots also rise on phones instead of
  sliding in from the side, for the same reason.
- **Animations that hold their end state** (`animation-fill-mode: both`
  or `forwards`) override `:hover` transforms. The download cards never
  lifted because of this. Use `backwards` for entrance animations.
- **Translucent buttons over confetti** look broken. The celebration's
  close button is solid.

## 8. Tests

Scenario **E6-11** in `site/tests/mascot.spec.ts`:

- the download celebration: the requested file is the right one, the
  platform label, focus, Esc, and "How to install it";
- a blocked download tab gets no celebration;
- the empty search and the 404 page;
- reduced motion: everything stands still;
- the homepage entrance, in order: peek, startle with "!", hidden, sneak,
  out, wave. It sits behind `main`, on top of the app window, then sits on
  the second promise card;
- on a phone: at most 80 px wide, inside the screen, and the page does not
  scroll sideways;
- walking: stepping feet, no hop, a transition of 0.7 s or more;
- the welcome: four visits give four different entrances one after
  another, and at nine screen sizes it stays on screen and off the name,
  layers, tagline and Skip button;
- download card hover and keyboard focus (lift, badge, mark), and nothing
  moving with reduced motion;
- the cost on a slowed phone (Chromium only);
- the chase: a shake starts it (startle, run, ghost cursor), links keep
  their pointer, holding still gets a grab, dashing off gets a trip or a
  huff, and it ends tired and goes back to waving. A second shake straight
  away does nothing;
- the chase never starts from touch or with reduced motion.

- the magic act at Pivot's section: wand, sparkles and the JPG/PNG tag,
  over Pivot's window and clear of its words, and still with motion off
  (P14-T115).

Scenario **E6-17** (same file): the Try page's guide, beside the window
and never over it, its wave, hop, think, point and joy, and stillness with
reduced motion.

`site/tests/news.spec.ts` covers the bell and the ringing Steward.

Run them with `make site-test`. One file at a time works too:
`npx playwright test mascot` inside the Playwright image. No `sleep` in
tests: wait for a state (`data-state`, `data-act`) with a timeout
(AGENTS.md rule 7). If you change a behaviour on purpose, update its
scenario in the same commit and say why in `docs/PROGRESS.md`.

## 9. How to change things

**Add a homepage station.** Add an object to `data-stations` in
`index.astro` with `at`, `hide`, `edge`, `along` and `act`. `hide` lists
selectors, most specific first, so phones and other layouts still find a
block. Check the phone layout: the block must exist there too.

**Add an act.**
1. Draw any new arm or mark inside the `home` pose in `Mascot.astro`.
2. Hide it by default in the `.hs-mascot :is(…) { display: none; }` rule.
3. Show it with `[data-act="name"] .hs-mascot …`.
4. Animate it inside the reduced-motion media query under
   `.js[data-motion="on"]`.
5. Use it from `home-steward.js` with `setAct("name")`.

**Add a welcome entrance.** Add a `[way, act, laterAct, ms]` entry to
`ways` in `Intro.astro`, a `[data-way="…"] .is-move` animation and its
keyframes in `styles.css`. Keep it finished by 2.45 s.

**Add a new pose.** Add it to `Props`, to `arms`, and to the pose
extras in `Mascot.astro`. Keep every shared part. Use the icon's colours.
Give it a job (rule 2 above) and a scenario.

**Change the size.** For the homepage, change `size()` in
`home-steward.js` and the `--hs-size` default in CSS. The phone scenario
limits its width. For the welcome, change the `.intro-steward` widths in
CSS (both the normal and the short-screen rule).

**Timing.** Homepage timings live in `home-steward.js` (`entrance`,
`peekaboo`, `goTo`, `scheduleIdle`, `stir`). Welcome timings live in CSS,
plus the later-act times in `Intro.astro`. Keep them short: about 2 s of
motion, then calm.

## 10. History

| Task | What changed |
|---|---|
| P6-T34 | The Steward is created; it rings the bell when notifications turn on |
| P6-T35 | Download celebration, empty search, 404 page |
| P6-T36 | The homepage companion: behind the page, section by section, peek-a-boo, walking |
| P6-T39 | Six welcome entrances |
| P6-T40 | Homepage Steward 30% bigger and there from the moment the page loads, with the startled entrance; welcome Steward 30% bigger, and centred under the tagline so it never covers the text |
| P6-T41 | The chase Easter egg: shake the mouse and it runs after a ghost pointer |
| P14-T82 | The guide on the Try page; blinking, looking and replaying shared by every Steward (`steward-life.js`) |
