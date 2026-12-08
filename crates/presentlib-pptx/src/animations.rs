//! Native OOXML `<p:transition>` and `<p:timing>` (build animations) emitters.

use presentlib_ir::{Animation, AnimationKind, Transition, TransitionKind};

pub fn transition_xml(tr: Option<Transition>) -> String {
    let Some(t) = tr else {
        return String::new();
    };
    let spd = if t.duration_ms <= 300 {
        "fast"
    } else if t.duration_ms >= 800 {
        "slow"
    } else {
        "med"
    };
    let elem = match t.kind {
        TransitionKind::Fade => "<p:fade/>",
        TransitionKind::Push => "<p:push dir=\"l\"/>",
        TransitionKind::Wipe => "<p:wipe dir=\"l\"/>",
        TransitionKind::Cut => "<p:cut/>",
        TransitionKind::Zoom => "<p:zoom dir=\"in\"/>",
    };
    format!("  <p:transition spd=\"{spd}\">{elem}</p:transition>\n")
}

/// Emit native OOXML `<p:timing>` click-sequence entrance animations for `(spid, Animation)` entries.
pub fn timing_xml(animated_shapes: &[(u32, Animation)]) -> String {
    if animated_shapes.is_empty() {
        return String::new();
    }
    let mut items: Vec<(usize, u32, Animation)> = animated_shapes
        .iter()
        .enumerate()
        .map(|(idx, (spid, anim))| (idx, *spid, *anim))
        .collect();
    items.sort_by_key(|(idx, _, anim)| (anim.order.unwrap_or(u32::MAX), *idx));

    let mut next_tn_id = 3u32;
    let mut click_pars = String::new();

    for (_, spid, anim) in items {
        let p1 = next_tn_id;
        let p2 = next_tn_id + 1;
        let p3 = next_tn_id + 2;
        let p4 = next_tn_id + 3;
        let p5 = next_tn_id + 4;
        next_tn_id += 5;

        let (preset_id, filter) = match anim.kind {
            AnimationKind::Appear => (1, None),
            AnimationKind::Fade => (10, Some("fade")),
            AnimationKind::FlyIn => (2, Some("slide(fromBottom)")),
            AnimationKind::Wipe => (22, Some("wipe(left)")),
        };
        let dur = anim.duration_ms.max(100);
        let effect_xml = if let Some(f) = filter {
            format!(
                "<p:animEffect transition=\"in\" filter=\"{f}\"><p:cBhvr><p:cTn id=\"{p5}\" dur=\"{dur}\"/><p:tgtEl><p:spTgt spid=\"{spid}\"/></p:tgtEl></p:cBhvr></p:animEffect>"
            )
        } else {
            String::new()
        };

        click_pars.push_str(&format!(
            r#"              <p:par>
                <p:cTn id="{p1}" fill="hold">
                  <p:stCondLst><p:cond delay="indefinite"/></p:stCondLst>
                  <p:childTnLst>
                    <p:par>
                      <p:cTn id="{p2}" fill="hold">
                        <p:stCondLst><p:cond delay="0"/></p:stCondLst>
                        <p:childTnLst>
                          <p:par>
                            <p:cTn id="{p3}" presetID="{preset_id}" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect">
                              <p:stCondLst><p:cond delay="0"/></p:stCondLst>
                              <p:childTnLst>
                                <p:set>
                                  <p:cBhvr>
                                    <p:cTn id="{p4}" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn>
                                    <p:tgtEl><p:spTgt spid="{spid}"/></p:tgtEl>
                                    <p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst>
                                  </p:cBhvr>
                                  <p:to><p:strVal val="visible"/></p:to>
                                </p:set>
                                {effect_xml}
                              </p:childTnLst>
                            </p:cTn>
                          </p:par>
                        </p:childTnLst>
                      </p:cTn>
                    </p:par>
                  </p:childTnLst>
                </p:cTn>
              </p:par>
"#
        ));
    }

    format!(
        r#"  <p:timing>
    <p:tnLst>
      <p:par>
        <p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot">
          <p:childTnLst>
            <p:seq concurrent="1" nextAc="seek">
              <p:cTn id="2" dur="indefinite" nodeType="mainSeq">
                <p:childTnLst>
{click_pars}                </p:childTnLst>
              </p:cTn>
              <p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst>
              <p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst>
            </p:seq>
          </p:childTnLst>
        </p:cTn>
      </p:par>
    </p:tnLst>
  </p:timing>
"#
    )
}
