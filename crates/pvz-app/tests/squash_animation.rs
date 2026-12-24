//! The squash's body animation layers the view selects from its logic state.

use std::path::Path;

use pvz_app::assets::AssetStore;
use pvz_core::reanim_defs;

fn pak() -> Option<std::path::PathBuf> {
    ["main.pak", "../../main.pak", "../../../main.pak"]
        .iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .map(|p| p.to_path_buf())
}

#[test]
fn the_squash_definition_carries_every_layer_the_view_plays() {
    let Some(pak) = pak() else {
        return;
    };
    let mut store = AssetStore::open(Some(&pak));
    let path = reanim_defs::reanim_file(reanim_defs::ReanimationType::ReanimSquash)
        .expect("the squash reanimation path");
    let reanim = store.reanim_whole(path).expect("the squash definition loads");
    for layer in ["anim_lookleft", "anim_lookright", "anim_jumpup", "anim_jumpdown"] {
        assert!(reanim.track_exists(layer), "missing layer {layer}");
    }
}
