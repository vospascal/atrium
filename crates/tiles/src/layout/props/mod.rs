//! Where the timber stands (`crate::prop`): bridges where paths cross water (`bridges`), fences along the
//! lines that keep stock in (`fences` says which, `line` has their geometry, `runs` makes them into posts and
//! bays, `ends` joins them to what stands already, which `built` holds), and the gates, stiles and junction
//! posts of the paths (`openings`). All of it follows from the finished layout; nothing is drawn by chance but
//! by place, so the same map and seed give the same props.

mod bridges;
mod built;
mod ends;
mod fences;
mod line;
mod openings;
mod runs;
mod site;
#[cfg(test)]
mod tests;

use crate::layout::Layout;
use crate::prop::Prop;

use site::Site;

/// Every prop of `layout`: the bridges first, then the fences and what stands in their openings, then the
/// junction posts.
pub(super) fn build(layout: &Layout) -> Vec<Prop> {
    let site = Site::new(layout);
    let mut built = built::Built::default();
    let bridges = bridges::build(&site);
    openings::dam_gates(&site, &bridges, &mut built);
    fences::build(&site, &mut built);
    openings::field_gates(&site, &mut built);
    ends::close_gaps(&site, &mut built);
    openings::junction_posts(&site, &mut built);
    bridges.into_iter().chain(built.finish()).collect()
}
