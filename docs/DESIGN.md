# Design

Follows Sorty's `DESIGN_SYSTEM.md` and Jack's `DESIGN.md`. Nothing was taken from Mastergrid: only its browser shortcut is on this computer.

**Idea:** your devices stand side by side on one shelf. The drawings share a baseline, so a new device joins the others instead of getting another box.

| From | What |
|---|---|
| Sorty | Glass rim, shadows and control surfaces, meaning colours, type sizes, corners, motion times, icon tile |
| Jack | Themes as four colours, with the rest calculated |

- **Glass means floating above.** Only the sidebar, dialogs, menus and messages are glass. Content is solid.
- **Glass costs little.** The sidebar has no blur, because only soft colour lies behind it. On Linux everything is solid unless you choose glass.
- **Six themes, light and dark.** Tests check each: text 7:1, quiet text and status colours 4.5:1, borders and focus 3:1.
- **Some light-mode colours are darker than Sorty's** (green, amber, red), because here they also sit on tinted frames.
- **Status is always written out.** The dot only repeats it.
- **Motion:** 80 to 140 ms, to show a press or something appearing. None with reduced motion, except a slow turn while checking.
- **Type:** Segoe UI Variable on Windows, Inter or Noto Sans on Linux. 12, 14, 16, 18 and 20 px.

## Design resources

Checked on 2026-12-23:

| Resource | Where | Used |
|---|---|---|
| Impeccable, Emil Kowalski's skills | Jack's project folder | Yes, their checklists |
| Taste, Brand identity, Stageshow, Oil UI, Ponytail, Cinetic, Reanimate, Motionmaxxing, Hallmark, Hairline | Jack's project folder | No |
| unslop | This session | No |
| 21st.dev, shadcn, Awwwards, Astryx | Set up for Jack only, not connected here | No |
| PostHog | Connected in this session | No, analytics needs your approval |
| Dimensional Drawing | Not found | No |
