# Website checklist

`[x]` means built and checked by a test, or by screenshots at five screen
sizes in light and dark. `[ ]` means not done, or built but not yet checked.
Website only: the Steward mascot never goes into the app.

## 1. Download page: platform cards

- [x] Separate cards for Ubuntu, Flatpak, Snapcraft and Arch Linux
- [x] Each card has colours and accents taken from its platform
- [x] Hover animations and interactive states: lift, glow, tilted badge and a light that follows the mouse, also from the keyboard (scenario; it found that the cards never lifted, now fixed)
- [x] Gradients and polished effects
- [x] Same layout on every card, with a distinct identity for each
- [x] A clear download button and organised details on each card
- [x] Works on desktop and phones (on phones the cards become a swipeable deck)
- [x] Follows common download-page practice: recommended choice first, file size and checksums, install steps one click away
- [x] Keeps Steward's own look

## 2. Mascot: character design

- [x] An original Steward mascot, for the website only
- [x] A recognisable shape: the app icon's stacked layers, with a face, bow tie and gloves
- [x] Uses Steward's colours (aubergine, orange, cream)
- [x] Not generic or childish (your call: please confirm from the screenshots)
- [x] Works at every size from 60 px to full screen
- [x] Looks the same in every pose: bell, parcel, magnifier, missing layer, homepage

## 3. Mascot: notifications

- [x] The mascot is part of the notification panel
- [x] The animation plays only once notifications are actually allowed
- [x] It rings a bell
- [x] Expressive gestures and smooth motion
- [x] Brief, and does not block the panel
- [x] With reduced motion it stands still, bell in hand (scenario)
- [x] Works on desktop and phones

## 4. Mascot: across the website

- [x] Each appearance has a job: notifications, downloads, empty search, missing page, homepage guide
- [x] Appearances match what the visitor is doing
- [x] Onboarding: the welcome screen is unchanged and the Steward joins it with one of six entrances, never the same twice running (scenario)
- [x] Celebrates successful actions (notifications on, download started)
- [ ] Loading states (decided against: pages load in well under a second, so there is nothing to wait for)
- [x] Empty states: a search that finds nothing, and the 404 page
- [x] No mascot in the guide, on the reviews page or in the menus
- [x] Same personality and motion style everywhere
- [x] Feels part of Steward's identity

## 5. Download page: celebration

- [x] Part of the download experience
- [x] Full-screen celebration only after the download has started; a blocked tab gets none (scenario)
- [x] Near-black background with a Steward gradient
- [x] The mascot is front and centre, delivering a parcel
- [x] Expressive animation: it arrives, jumps and breathes
- [x] Confetti, stars and a soft glow
- [x] "Ready to go! Your download has started."
- [x] Colours taken from the chosen platform
- [x] Same behaviour for all four platforms
- [x] Smooth in and out; fits phones, sideways phones and short screens
- [x] Not flashy: about two seconds of motion, then calm; Esc or "Back to downloads" closes it

## 6. Homepage: background mascot

- [x] Lives on the homepage, from the top to the last section
- [x] Sits behind the page content
- [x] Never covers text or buttons, and clicks go straight through it
- [x] Walks between spots with stepping feet, sits, waves, points and thinks (scenario)
- [x] Idle motion: blinks, looks around, small waves, falls asleep after a minute
- [x] Changes place on its own
- [x] Action and place fit each section (peeks from behind the app window, points at the tour, sits on the cards, thinks next to the AI section)
- [x] Follows the visitor's scrolling, section by section
- [x] Smooth moves between spots
- [x] Same character as everywhere else
- [x] Lightweight: on a phone slowed four times, ten seconds of scrolling cost 25 ms more script and no frames (scenario, middle of three runs)
- [x] Every screen size, smaller on phones; the page no longer scrolls sideways on phones (scenario)
- [x] With reduced motion it stands still at each spot (scenario)
- [x] The homepage stays easy to read and use

## 7. Notifications and announcements (added)

- [x] A bell next to the light/dark switch, with a count of what is new
- [x] Notifications stay off until the visitor turns them on
- [x] New Steward versions and website changes arrive as notifications
- [x] The newest item shows as an announcement bar until it is closed
- [x] The same news as an Atom feed

## 8. Home link in the menu (added)

- [x] A Home item in the site menu, current on the homepage only
- [x] Home opens the homepage without the welcome screen
- [x] The Steward logo and opening the website still show the welcome screen

## 9. News panel: Notify me always in view (added)

- [x] Title at the top and Notify me at the bottom stay fixed; only the list scrolls
- [x] Shadows show when there is more above or below
- [x] Fits a phone screen
- [x] Newest first, versions before website news on the same day

## 10. Faster website tests (added)

- [x] Downloaded npm packages are kept between runs (from 123 s to 8 s)
- [x] Packages are fetched again only when the lock file changes

## Still to do

- Loading states (section 4): left out on purpose, as pages load in well under a second. Say if you want one anyway.
- Your call: whether the mascot reads as not childish (section 2).
