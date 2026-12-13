# presentlib branding

Name: presentlib (lowercase). Primary tagline: **Presentations as code.** Optional secondary phrase: Create. Compose. Compile. Lead technical copy with HTML/CSS to native editable PowerPoint and browser-free Rust compilation. Positioning: Open-source infrastructure for programmable presentations.

Wordmark lettering is outlined from Arimo Bold (SIL Open Font License 1.1); no font files are included. The geometric PL mark represents composition and modularity. Use the light/dark wordmarks in [assets/branding](assets/branding/), leave clear space around the mark, and avoid gradients, stretching, or implying Microsoft affiliation.

Palette: deep ink #172D38, compiler teal #159A91, mint #48D0BF, canvas #F7F9F8, slate #64748B. Use dark ink for body text on light surfaces and mint on dark surfaces. Keep accent usage restrained.

The social preview source is [social-preview.svg](assets/branding/social-preview.svg), 1280 × 640. The docs publication pipeline rasterizes it with `rsvg-convert` and publishes the PNG at `assets/landing/social-preview.png` on the website for Open Graph. To generate a copy for repository settings, run `rsvg-convert -w 1280 -h 640 -o social-preview.png assets/branding/social-preview.svg`.
