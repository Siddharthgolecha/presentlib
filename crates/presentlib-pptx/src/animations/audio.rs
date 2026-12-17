//! Native effect sounds and background media timeline entries.

use presentlib_xml::El;

use super::{IdGen, cond_list, ctn, navigation_cond, target_shape};

pub(crate) fn sound_target(tag: &'static str, source: &str, rid: &str) -> El {
    let name = source.rsplit(['/', '\\']).next().unwrap_or(source);
    El::new(tag).attr("r:embed", rid).attr("name", name)
}

fn effect_begin(event: &str, master: u32) -> El {
    El::new("p:cond")
        .attr("evt", event)
        .attr("delay", "0")
        .child(El::new("p:tn").attr("val", master))
}

pub(crate) fn effect_sound(master: u32, source: &str, rid: &str) -> El {
    let timing = El::new("p:cTn")
        .attr("display", 0)
        .attr("masterRel", "sameClick")
        .child(El::new("p:stCondLst").child(effect_begin("begin", master)))
        .child(navigation_cond("p:endCondLst", "onStopAudio"));
    El::new("p:subTnLst").child(
        El::new("p:audio").child(
            El::new("p:cMediaNode")
                .child(timing)
                .child(El::new("p:tgtEl").child(sound_target("p:sndTgt", source, rid))),
        ),
    )
}

#[derive(Clone, Copy)]
pub(crate) struct MusicTiming {
    pub shape: u32,
    pub slides: u32,
    pub loop_playback: bool,
}

impl MusicTiming {
    pub(super) fn entry(self, ids: &mut IdGen) -> El {
        let outer = ids.next();
        let inner = ids.next();
        let play = self.play(ids);
        El::new("p:par").child(
            ctn(outer)
                .attr("fill", "hold")
                .child(cond_list("p:stCondLst", "indefinite").child(effect_begin("onBegin", 2)))
                .child(
                    El::new("p:childTnLst").child(
                        El::new("p:par").child(
                            ctn(inner)
                                .attr("fill", "hold")
                                .child(cond_list("p:stCondLst", "0"))
                                .child(El::new("p:childTnLst").child(play)),
                        ),
                    ),
                ),
        )
    }

    pub(super) fn play(self, ids: &mut IdGen) -> El {
        let id = ids.next();
        let command = El::new("p:cmd")
            .attr("type", "call")
            .attr("cmd", "playFrom(0.0)")
            .child(
                El::new("p:cBhvr")
                    .child(ctn(ids.next()).attr("dur", 1).attr("fill", "hold"))
                    .child(target_shape(self.shape, None)),
            );
        El::new("p:par").child(
            ctn(id)
                .attr("presetID", 1)
                .attr("presetClass", "mediacall")
                .attr("presetSubtype", 0)
                .attr("fill", "hold")
                .attr("nodeType", "withEffect")
                .child(cond_list("p:stCondLst", "0"))
                .child(El::new("p:childTnLst").child(command)),
        )
    }

    pub(super) fn node(self, ids: &mut IdGen) -> El {
        let timing = ctn(ids.next())
            .attr_opt("repeatCount", self.loop_playback.then_some("indefinite"))
            .attr("fill", "hold")
            .attr("display", 0)
            .child(cond_list("p:stCondLst", "indefinite"))
            .child(navigation_cond("p:endCondLst", "onStopAudio"));
        El::new("p:audio").child(
            El::new("p:cMediaNode")
                .attr("vol", 80000)
                .attr("numSld", self.slides)
                .attr("showWhenStopped", 0)
                .child(timing)
                .child(target_shape(self.shape, None)),
        )
    }
}
