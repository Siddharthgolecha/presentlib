# Sources

The chapter 6 decks tell the story of NASA's Artemis II mission. Every figure in them comes from the NASA pages below, all retrieved on 19 December 2026. `artemis-ii.json` keeps the published values in NASA's own units with a source key for each, and `artemis.js` converts them to metric when the deck builds.

NASA does not endorse these decks or presentlib.

## Mission figures

| Key | Page | Published | Used for |
| --- | --- | --- | --- |
| `launch` | [Artemis II launch day updates](https://www.nasa.gov/blogs/missions/2026/04/01/live-artemis-ii-launch-day-updates/) | 1 April 2026 | Liftoff at 6:35 p.m. EDT from Launch Complex 39B, booster share of thrust, core stage separation |
| `tli` | [Flight day 2: Orion completes TLI burn](https://www.nasa.gov/blogs/missions/2026/04/02/artemis-ii-flight-day-2-orion-completes-tli-burn-crew-begins-journey-to-the-moon/) | 2 April 2026 | Translunar injection at 7:49 p.m. EDT, 5 min 50 s burn, 6,700 lbf engine |
| `record` | [Artemis II crew eclipses record for farthest human spaceflight](https://www.nasa.gov/news-release/nasas-artemis-ii-crew-eclipses-record-for-farthest-human-spaceflight/) | 6 April 2026 | 252,756 miles from Earth, the 248,655-mile Apollo 13 record, 4,067 miles above the far side |
| `fd10` | [Flight day 10: crew sets for final burn, splashdown](https://www.nasa.gov/blogs/missions/2026/04/10/artemis-ii-flight-day-10-crew-sets-for-final-burn-splashdown/) | 10 April 2026 | Planned entry timeline: separation, raise burn, entry interface, parachute altitudes, blackout, peak load |
| `reentry` | [Flight day 10: re-entry live updates](https://www.nasa.gov/blogs/missions/2026/04/10/artemis-ii-flight-day-10-re-entry-live-updates/) | 10 April 2026 | Splashdown at 8:07 p.m. EDT off San Diego, flown parachute altitudes (23,400 ft and 5,400 ft), handover to the recovery team |
| `houston` | [Artemis II astronauts back in Houston, reunite with families](https://www.nasa.gov/blogs/missions/2026/04/11/artemis-ii-astronauts-back-in-houston-reunite-with-families/) | 11 April 2026 | Return to Houston and the crew's postflight work |
| `milestones` | [Artemis II mission milestones: an image and video recap](https://www.nasa.gov/centers-and-facilities/johnson/artemis-ii-mission-milestones-an-image-and-video-recap/) | 21 April 2026 | 694,481 miles flown |
| `crew` | [NASA names astronauts to next Moon mission](https://www.nasa.gov/centers-and-facilities/marshall/nasa-names-astronauts-to-next-moon-mission-first-crew-under-artemis/) | 5 April 2023 | Crew roles and earlier flights |
| `sls` | [Space Launch System fact sheet](https://www.nasa.gov/wp-content/uploads/2023/07/0080-sls-fact-sheet-jun2023-508-1.pdf) | June 2023 | 322 ft, 5.75 million lb, 8.8 million lbf, 15% more thrust than Saturn V, more than 27 t to the Moon |
| `presskit` | [Artemis II press kit](https://www.nasa.gov/wp-content/uploads/2026/01/artemis-ii-press-kit.pdf) | January 2026 | Free-return trajectory and its figure-eight shape |
| `mission` | [Artemis II mission page](https://www.nasa.gov/mission/artemis-ii/) | | The external link on the agenda slide |

The motion deck draws the free-return path to show its shape, not to scale.

## Photographs

NASA photographs are not copyrighted in the United States and are used here under NASA's media usage guidelines. Each one is credited on the slide where it appears. The NASA insignia shows in the background of the crew photo as part of the scene; the decks do not use it as a logo.

| File | Subject | Credit | NASA ID | Changes |
| --- | --- | --- | --- | --- |
| `assets/artemis-ii-launch.jpg` | Artemis II lifts off from Launch Complex 39B, 1 April 2026 | NASA/Michael DeMocker | [SLS_MAF_20260401_ArtemisIILaunch_03](https://images.nasa.gov/details/SLS_MAF_20260401_ArtemisIILaunch_03) | Resized for the Escape Velocity cookbook example, copied from there |
| `assets/artemis-ii-earthset.jpg` | Earthset from Orion during the lunar flyby, 6 April 2026 | NASA | [art002e021278](https://images.nasa.gov/details/art002e021278) | Resized for the Escape Velocity cookbook example, copied from there |
| `assets/artemis-ii-crew.jpg` | Hansen, Koch, Glover and Wiseman back in Houston, 11 April 2026 | NASA/Helen Arase Vargas | [jsc2026e022311](https://images.nasa.gov/details/jsc2026e022311) | Cropped to the crew and downscaled |
| `assets/artemis-ii-parachutes.jpg` | Orion under its three main parachutes before splashdown, 10 April 2026 | NASA/Josh Valcarcel | [KSC-20260410-PH-JNV01_0001](https://images.nasa.gov/details/KSC-20260410-PH-JNV01_0001) | Downscaled |
| `assets/artemis-ii-recovery.jpg` | Navy divers and the crew on a raft as a helicopter arrives, 10 April 2026 (NASA photo jsc2026e022261) | NASA/James Blair | [JB5_0855](https://images.nasa.gov/details/JB5_0855) | Downscaled |
| `assets/artemis-ii-heat-shield.jpg` | An engineer inspects the Artemis II heat shield at Kennedy, 30 April 2026 | NASA/Kevin Davis | [KSC-20260430-PH_KED01-0629](https://images.nasa.gov/details/KSC-20260430-PH_KED01-0629) | Downscaled |
| `assets/earth.png` | The Blue Marble, Apollo 17, 1972 | NASA/JSC | [AS17-148-22727](https://images.nasa.gov/details/AS17-148-22727) | Cut out and downscaled for the Escape Velocity cookbook example, copied from there |
| `assets/moon.png` | Full Moon from the Lunar Reconnaissance Orbiter | NASA/GSFC | [GSFC_20171208_Archive_e000868](https://images.nasa.gov/details/GSFC_20171208_Archive_e000868) | Cut out and downscaled for the Escape Velocity cookbook example, copied from there |

## Sound

`audio/ping.wav` is an original chime from the Escape Velocity cookbook example, where `tools/sfx.py` synthesizes it from oscillators and envelopes. It is part of this repository and shares its Apache-2.0 licence.
