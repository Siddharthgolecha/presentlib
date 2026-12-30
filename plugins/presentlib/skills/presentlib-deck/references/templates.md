# Working on a corporate template

Read this when the deck has a template (`template="brand.potx"`, `--template`, or a `.potx` or `.pptx` the user supplies). A template is the owner's design. Create freely inside its frame, and leave the frame alone. A deck that looks right only on the day you built it does not follow the template. It must still follow it when someone edits the master, changes a slide's layout, or moves to the template's next revision.

This file is about the decisions. The commands, attributes, policy file, exception rules and conformance checks are in [Templates and reuse](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/07-templates-and-reuse.md#corporate-templates) for your installed version. Read that chapter before starting.

## What follows the template, and what stays

Every object on a slide falls into one of these classes:

| Class | Example | Follows a master or theme edit? |
|---|---|---|
| **A. Bound, inheriting** | A title in the title placeholder with no font, size or colour of its own | Yes: frame, size, font and colour |
| **B. Bound, explicit** | A title with its own font size | Only the properties you left unset |
| **C. Free, theme-linked** | A diagram coloured with theme colours, with text in the theme fonts | Colours and fonts; its position stays |
| **D. Free, literal** | A fixed hex fill or a named typeface | No |
| **E. Template-supplied** | Footer, slide number, the master's artwork | Yes |
| **F. Reused verbatim** | An approved sample slide imported as it is | Only with the owner's approval |

Aim for A, C and E. Every B and D is a value the template no longer controls. Use one only when you mean it, and declare it as an exception.

**Never write a value you mean to inherit.** A size, font or colour you write stays fixed even when it equals today's inherited value, so it stops following the template when the template changes. Leave it unset.

## Read the template's own rules

Start from the template's brief (the guide shows how to generate it). Before listing slides:

- **Read the rules written into the sample slides,** not only their titles. Templates often state, inside their samples: title sizes and line limits, sentence case, covers that must be used exactly as provided, where citations go, and the grammar of their timelines, process diagrams and charts.
- **Tell the user that the template has such rules,** and list the ones that apply to this deck.
- Note each master's fonts and colours, the layout families and their content regions, and the quirks, such as dark layouts and layout names shared by several masters.

## Plan each slide onto the template

In the slide plan, give each slide its layout family and, where one fits, its sample slide. Then work in this order, and stop at the first step that fits:

1. **A sample slide** extracted from the template, keeping its native structure and its source line.
2. **A stock layout,** when no sample fits.
3. **A new layout in an extended copy of the template,** when no stock layout fits, based on the nearest stock layout.
4. **A declared exception,** as a last resort, with the rule and a reason, where it happens.

A free element (a chart, a diagram, cards) goes inside the layout's content region. It never goes over the title, the footer band or the master's artwork, a small logo included.

- **Placeholders.** Put text in placeholders and leave its size, font, colour and position unset. Choose the layout whose placeholders fit the content (a large-title or small-title variant, two columns, a table layout) instead of restyling a placeholder.
- **Headline fit.** The title must fit its frame at the layout's size. Shorten the headline or choose a layout with a larger title. Don't shrink the font.
- **Colours and fonts.** Use the theme's colours and fonts, so they follow theme edits. A literal value is class D.
- **Fill the slots.** A slot left half empty looks unfinished. Grow the visual or the type to the slot, within the template's sizes.

## Decisions that belong to the owner

- **Verbatim reuse.** Reusing a sample slide as it is needs the owner's approval, recorded against the template revision. Ask the user before approving one. Only they can say the slide may be reused unchanged.
- **Migration to a new revision.** A layout matched only by its position needs a person to accept it. Look at the before-and-after contact sheet and ask the user before accepting one. Rebuild strictly afterwards and look at every slide.
- **Approved sizes.** Sizes the owner approves for every deck belong in the template policy, not in repeated exceptions.

## Hand-over

- Lint and build cleanly with the template's conformance checks, at the fidelity level the task calls for.
- Give the user the conformance summary: which slides conform, the exceptions by rule, and the objects by class. List each exception with its reason, and every class B and D object that is not deliberate.
- Read the sample-slide rules again. The automatic checks cover inheritance and geometry; the samples can also require a particular citation, title or cover treatment.
- Say which slides use extracted samples, which layouts you added to the extended template, and which slides, if any, reuse an approved sample verbatim.
