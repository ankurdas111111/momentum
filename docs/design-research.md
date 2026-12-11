# Design research (2026-12-05)

Lazyweb was not connected; evidence comes from opened public pages. Each row was opened and read.

| Reference | Evidence | Decision | Where it shows up |
|---|---|---|---|
| Things 3 features, https://culturedcode.com/things/features/ | "the Today list is your go-to place for all daily activities"; "This Evening" keeps later to-dos "in their own discrete list"; Upcoming plans the week | **Adopt**: Today is one list split into Workday / Night. **Adapt**: Upcoming becomes the next-week planner in Weekly review | `src/features/today`, `src/features/analytics/WeeklyReview.tsx` |
| Microsoft NavigationView, https://learn.microsoft.com/en-us/windows/apps/design/controls/navigationview | "We recommend left navigation when you have 5-10 equally important top-level navigation categories"; Settings as a separate optional entry | **Adopt**: left sidebar, 7 sections + Settings pinned to the bottom, icon + label, keyboard shortcuts | `src/App.tsx` |
| Linear UI redesign, https://linear.app/now/how-we-redesigned-the-linear-ui | themes from "base color, accent color, and contrast"; less blue in chrome for "a more neutral and timeless appearance"; reduced visual noise; display face for headings | **Adopt**: neutral chrome, one accent, few tokens, light + dark from the same structure. **Adapt**: system fonts (SF / Segoe) instead of Inter for native feel and no bundled fonts | `src/styles/tokens.css` |
| Session, https://www.stayinsession.com/ | after a session "asks you what you learned"; end-of-day review | **Adopt**: completing a task asks for evidence. **Reject**: app/website blocking (OS-invasive, out of v1 scope) | `CompleteDialog.tsx`, `FocusBar.tsx` |
| Anki manual, https://docs.ankiweb.net/getting-started.html | you "tell Anki how well you remembered", Anki picks the next interval; New / Learning / Review states | **Adapt**: revision-due counts are first-class; confidence 1-5 after each attempt drives the interval. **Reject**: dense statistics screens | DSA tracker, `services/revision.rs` |

Not usable: Apple HIG sidebars page did not render without JavaScript, so it is not cited.

Avoided on purpose: multiple accent colours, card-per-metric dashboards.

Owner override (2026-12-05): streak badges and a flame icon are in (static gold flame beside the
count, no looping animation) and confetti on earned moments only (new badge, milestone,
independent implementation/explanation, coming back after a break). Confetti respects reduced
motion and can be switched off in Settings (Celebrations). Kept non-punishing: a day counts at the minimum
target, one missed day per week is forgiven, today can't break a streak, badges (3/7/14/30/60/100)
are kept once earned, and a broken streak is never announced. Rules: `services/streaks.rs`.

Owner override (2026-12-08): "dull" → a livelier but professional look (`src/styles/vivid.css`, loaded last).
A first rainbow pass was rejected as "too much"; the kept direction, from Lazyweb references opened that day
(Brilliant: clean base, colour in status chips; Reclaim: colour-coded sidebar; Duolingo/Finch: visible rewards)
and macOS System Settings (coloured icon tiles with white glyphs in a neutral sidebar):

| Decision | Where |
|---|---|
| **Adopt** coloured section icon tiles, duotone glyphs (outline + soft fill), new Today/My plan icons | `components/Icon.tsx`, `App.tsx` `.nav-icon` |
| **Adopt** colour only where it means something: track edge on task cards, status on countdown, day level on the Low/Normal/High thumb | `vivid.css` |
| **Adopt** quiet texture: fine grain + faint colour wash, white cards with a top highlight, frosted sidebar and focus bar | `vivid.css` |
| **Adopt** short, one-shot motion: page fade, tile pop on navigation, single bar sheen, done badge, hover lifts | `vivid.css` (all off under reduced motion) |
| **Reject** gradient text, multi-hue gradients on chrome, looping glows (read as gimmicky) | — |
