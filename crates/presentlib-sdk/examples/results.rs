use presentlib_sdk::{Element, Kind, Presentation, session::Session};

fn main() -> Result<(), String> {
    let mut deck = Presentation::new("Quarterly results");
    let slide = deck.add_slide("overview");
    slide.add(Element::new(Kind::H1, "heading").text("Quarterly results"));
    let row = slide.add(Element::new(Kind::Row, "metrics").attr("gap", "16pt"));
    row.add(
        Element::new(Kind::P, "revenue")
            .attr("flex", "1")
            .text("Revenue grew by 12%"),
    );
    row.add(
        Element::new(Kind::P, "margin")
            .attr("flex", "1")
            .text("Operating margin increased"),
    );
    let mut session = Session::new(None);
    let mut compiled = deck
        .compile(&mut session, false)
        .map_err(|e| format!("{e:?}"))?;
    let bytes = compiled.pptx_bytes().map_err(|e| format!("{e:?}"))?;
    std::fs::write("target/results.pptx", bytes).map_err(|e| e.to_string())
}
