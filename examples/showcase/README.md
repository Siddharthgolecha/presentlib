# Real-world showcase

Two fictional case studies demonstrate how presentlib can support a decision, not just display individual features. The companies, figures and pilot target are invented. The PNGs below are rendered from the generated PowerPoint files using LibreOffice and Ghostscript; appearance can differ in PowerPoint or with other fonts.

Build from the repository root (with `presentlib` on your PATH):

```sh
presentlib build examples/showcase/harbor/deck.html -o examples/showcase/harbor/deck.pptx --strict
presentlib build examples/showcase/clinic/deck.html -o examples/showcase/clinic/deck.pptx --strict
```

The checked-in PPTX files are ready to open and edit. To refresh the PNGs after rebuilding, convert each PPTX to PDF with LibreOffice, then render its PDF with Ghostscript at 110 dpi. For example, use separate output directories because both files are named `deck.pptx`:

```sh
mkdir -p /tmp/harbor-preview examples/showcase/harbor/images
soffice --headless --convert-to pdf --outdir /tmp/harbor-preview examples/showcase/harbor/deck.pptx
gs -q -dSAFER -dBATCH -dNOPAUSE -sDEVICE=png16m -r110 \
  -sOutputFile=examples/showcase/harbor/images/slide-%02d.png /tmp/harbor-preview/deck.pdf
```

## Harbor Market: operating review

[Source](harbor/deck.html) · [PowerPoint](harbor/deck.pptx) · [CSV data](harbor/metrics.csv)

An executive decision story using build-time CSV and JavaScript, an editable native chart and table, a native flow diagram, speaker notes and custom styling. Update the CSV and rebuild to change the chart and detail table; the narrative headlines are editorial and must be reviewed separately.

The operating model uses CSS Flexbox to centre the steps on a shared line and leave equal gaps between the boxes. The arrows attach to the editable PowerPoint shapes by ID.

![Harbor cover](harbor/images/slide-01.png)
![Harbor decision](harbor/images/slide-02.png)
![Harbor trend](harbor/images/slide-03.png)
![Harbor operating model](harbor/images/slide-04.png)
![Harbor detail](harbor/images/slide-05.png)
![Harbor next steps](harbor/images/slide-06.png)

## Clinic access: service-design proposal

[Source](clinic/deck.html) · [PowerPoint](clinic/deck.pptx)

A service improvement proposal combining a journey, editable native bar chart and measurement table. Its pilot target is a hypothesis, not a result.

![Clinic cover](clinic/images/slide-01.png)
![Clinic problem](clinic/images/slide-02.png)
![Clinic journey](clinic/images/slide-03.png)
![Clinic pilot](clinic/images/slide-04.png)
![Clinic measurement](clinic/images/slide-05.png)

## Explore more capabilities

These case studies are curated examples, not an exhaustive feature catalog. For chart types and SmartArt see the [chart gallery](../charts_gallery.html) and [SmartArt gallery](../smartart_gallery.html). The [guide examples](../guide/) cover images, SVG, icons, equations, code, shapes and connectors, animation, links, templates, Python and more. The [diagram provider example](../diagram-providers/) shows external diagram integrations. See the [HTML reference](../../docs/html-reference.md) and [guide](../../docs/guide/index.md) for supported features and limitations.
