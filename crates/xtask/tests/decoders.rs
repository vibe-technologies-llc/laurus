use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use xtask::decoders::{Answer, Slip, holds_targets, is_of_tests, reads, slips, targets_in};

use self::{Answer::*, Why::*};

const NOT_SOURCE: [&str; 2] = ["target", ".git"];
const LEFT_OUT: [&str; 2] = ["laurus-fuzz", "xtask"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    AnyLettersWillDo,
    CheckedByWhoeverHandsItOver,
    GivenByThePerson,
    GivenByTheSystem,
    MadeByOurBuild,
    MadeByUsInMemory,
    ReadForTestsAlone,
    VouchedForByItsDigest,
}

const MATERIALS: &[&str] = &[
    "a_material_of_any_text_is_read_and_written_as_the_same_or_refused",
    "what_is_worn_by_any_text_is_read_and_written_as_the_same",
];
const OWN_FILES: &[&str] = &[
    "a_material_of_any_text_is_read_and_written_as_the_same_or_refused",
    "a_file_of_shared_values_of_any_text_is_read_and_written_as_the_same_or_refused",
];
const SHARED_VALUES: &[&str] =
    &["a_file_of_shared_values_of_any_text_is_read_and_written_as_the_same_or_refused"];
const NODES: &[&str] =
    &["a_material_of_any_nodes_is_read_and_written_as_the_same_and_told_whole_or_refused"];
const SLANG: &[&str] = &["a_surface_of_any_slang_is_read_into_whole_nodes_or_refused"];
const EFFECTS: &[&str] =
    &["an_effect_of_any_nodes_is_read_and_written_as_the_same_and_made_whole_or_refused"];
const STORIES: &[&str] = &["a_story_of_any_text_is_read_and_written_as_the_same_or_refused"];
const CASTS: &[&str] = &["a_cast_of_any_text_is_read_and_written_as_the_same_or_refused"];
const MERGED_STORIES: &[&str] = &[
    "a_story_changed_in_two_places_is_one_that_reads_again",
    "a_cast_changed_in_two_places_is_one_that_reads_again",
];
const PICTURES: &[&str] = &[
    "a_png_of_any_bytes_is_a_picture_or_refused",
    "a_jpeg_of_any_bytes_is_a_picture_or_refused",
    "a_webp_of_any_bytes_is_a_picture_or_refused",
];
const FIGURES: &[&str] = &["a_figure_of_any_text_is_a_model_or_refused_and_written_as_the_same"];
const ASEPRITES: &[&str] = &["an_aseprite_of_any_bytes_is_a_picture_or_refused"];
const LOOSE_SHEETS: &[&str] = &["a_loose_sheet_of_any_picture_is_cut_apart_or_refused"];
const RADIANCES: &[&str] = &["a_radiance_file_of_any_bytes_is_a_sky_or_refused"];
const OPENEXRS: &[&str] = &["an_openexr_file_of_any_bytes_is_a_sky_or_refused"];
const PROFILES: &[&str] = &["a_profile_of_any_bytes_is_a_space_of_finite_colours_or_told_why_not"];
const GRADING_TABLES: &[&str] =
    &["a_cube_of_any_text_is_a_table_that_gives_finite_light_or_refused"];
const KTX2S: &[&str] = &["a_ktx2_of_any_bytes_is_a_texture_or_refused"];
const MODELS: &[&str] = &[
    "a_model_of_any_bytes_is_whole_or_refused",
    "a_file_on_a_shelf_is_whole_stepped_up_or_refused",
];
const PRESSED: &[&str] = &[
    "what_is_pressed_of_any_bytes_comes_out_whole_or_is_refused",
    "a_file_on_a_shelf_is_whole_stepped_up_or_refused",
];
const STORED: &[&str] = &[
    "a_model_of_any_bytes_is_whole_or_refused",
    "a_texture_of_any_bytes_is_whole_or_refused",
    "a_pack_of_any_bytes_is_read_to_its_end_or_refused",
    "a_file_on_a_shelf_is_whole_stepped_up_or_refused",
    "a_portrait_of_any_bytes_is_a_picture_or_refused",
    "a_panorama_of_any_bytes_is_whole_or_refused",
    "a_sky_kept_in_one_texture_is_stepped_up_or_refused_whatever_its_bytes",
    "a_note_of_a_sky_of_any_bytes_is_a_name_or_refused",
    "a_worked_surface_of_any_bytes_is_whole_or_refused",
];
const TEXTURES: &[&str] = &[
    "a_texture_of_any_bytes_is_whole_or_refused",
    "a_dds_of_any_bytes_is_a_texture_or_refused",
];
const SIDES: &[&str] = &[
    "a_dds_of_any_bytes_is_a_texture_or_refused",
    "a_ktx2_of_any_bytes_is_a_texture_or_refused",
];
const TEXTURES_BY_LEVELS: &[&str] = &[
    "a_texture_of_any_bytes_is_whole_or_refused",
    "a_file_on_a_shelf_is_whole_stepped_up_or_refused",
];
const IMPORTS: &[&str] = &[
    "a_glb_of_any_bytes_is_a_model_or_refused",
    "a_gltf_document_of_any_words_is_a_model_or_refused",
    "a_glb_of_views_made_small_is_a_model_or_refused",
    "a_gltf_document_that_says_anything_of_views_made_small_is_a_model_or_refused",
];
const OBJS: &[&str] = &["an_obj_of_any_text_is_a_model_or_refused"];
const MATERIALS_OF_AN_OBJ: &[&str] =
    &["materials_of_any_text_are_worn_by_an_obj_that_stands_as_it_was"];
const FBXS: &[&str] = &[
    "an_fbx_of_any_bytes_is_a_model_or_refused",
    "an_fbx_of_any_text_is_a_model_or_refused",
];
const PICTURES_BESIDE: &[&str] = &["a_picture_of_any_name_is_found_inside_the_folder_or_nowhere"];
const FOLDED: &[&str] = &[
    "a_folded_mesh_of_any_bytes_holds_no_more_than_was_promised_or_is_refused",
    "a_glb_of_views_made_small_is_a_model_or_refused",
];
const SQUEEZED: &[&str] = &[
    "what_is_squeezed_into_any_bytes_comes_out_as_long_as_it_says_or_is_refused",
    "a_glb_of_views_made_small_is_a_model_or_refused",
];
const NAMES_OF_FILES: &[&str] = &[
    "a_link_of_any_words_stays_in_its_folder_or_is_refused",
    "a_file_of_any_name_is_found_within_its_folders_alone",
];
const SOUNDS: &[&str] = &[
    "a_wave_of_any_bytes_is_a_sound_or_refused",
    "an_mp3_of_any_bytes_is_a_sound_or_refused",
    "a_vorbis_file_of_any_bytes_is_a_sound_or_refused",
    "an_opus_file_of_any_bytes_is_a_sound_or_refused",
    "a_flac_file_of_any_bytes_is_a_sound_or_refused",
];
const KEPT_SOUNDS: &[&str] =
    &["a_sound_kept_of_any_bytes_is_read_from_within_itself_or_as_it_lies"];
const TAILORED: &[&str] =
    &["what_is_done_to_files_said_in_any_text_is_read_and_written_as_the_same_or_refused"];
const SCENES: &[&str] = &[
    "a_scene_of_any_text_is_read_and_written_as_the_same_or_refused",
    "prefabs_of_any_text_unfold_into_what_folds_back_or_are_refused",
    "changes_of_any_text_are_read_and_written_as_the_same_or_refused",
    "a_game_of_any_scene_plays_or_is_refused",
];
const TELLINGS: &[&str] =
    &["what_is_told_in_any_bytes_is_followed_and_told_again_as_the_same_or_refused"];
const LAMPS: &[&str] =
    &["what_a_lamp_says_of_itself_in_any_words_is_an_order_of_three_colours_or_none"];
const VERSIONS_OF_A_SCENE: &[&str] = &[
    "a_scene_of_any_text_is_read_and_written_as_the_same_or_refused",
    "a_scene_merged_with_any_two_others_is_one_that_reads_again_whatever_is_answered",
];
const PROJECTS: &[&str] = &[
    "a_project_of_any_text_is_read_and_written_as_the_same_or_refused",
    "a_project_of_any_text_makes_its_game_or_is_refused",
];
const MANIFESTS: &[&str] = &["a_manifest_of_any_text_is_read_and_written_as_the_same_or_refused"];
const MODS_CHOSEN: &[&str] =
    &["which_mods_are_played_in_any_text_is_read_and_written_as_the_same_or_refused"];
const ALTERED: &[&str] = &[
    "a_file_of_changes_of_any_text_alters_a_scene_and_a_table_or_is_refused",
    "a_file_of_any_text_is_altered_or_refused",
    "the_changes_between_any_two_files_lead_from_one_to_the_other_or_are_not_said",
];
const MARKS: &[&str] = &["a_mark_of_any_words_names_a_report_in_its_folder_or_none"];
const PROGRAMS: &[&str] = &["a_program_of_any_bytes_is_judged_and_its_engine_found_or_neither"];
const COPIED_PARTS: &[&str] =
    &["a_part_copied_of_any_text_is_read_and_written_as_the_same_or_refused"];
const KEYS_OF_LANES: &[&str] = &["keys_of_any_text_are_read_and_written_as_the_same_or_refused"];
const MADE_CLIPS: &[&str] = &[
    "a_made_clip_of_any_text_is_read_and_written_as_the_same_or_refused",
    "a_made_clip_of_any_text_is_laid_into_one_its_rig_can_play_or_refused",
];
const CLIPS: &[&str] = &["clips_of_any_text_are_read_and_written_as_the_same_or_refused"];
const KINDS: &[&str] = &["kinds_of_tiles_of_any_text_are_read_and_written_as_the_same_or_refused"];
const FEELS: &[&str] = &["how_tiles_feel_in_any_text_is_read_and_written_as_the_same_or_refused"];
const CYCLES: &[&str] = &["cycles_of_any_text_are_read_and_written_as_the_same_or_refused"];
const FILES_A_LINE_EACH: &[&str] =
    &["the_files_one_is_taken_of_are_read_of_any_text_and_written_as_the_same"];
const SHAPES: &[&str] =
    &["a_flat_shape_of_any_corners_is_cut_into_no_more_than_it_may_have_or_refused"];
const TILES: &[&str] = &["a_grid_of_tiles_of_any_text_is_read_and_written_as_the_same_or_refused"];
const PREFERENCES: &[&str] =
    &["preferences_of_any_text_are_read_and_written_as_the_same_or_refused"];
const TYPED_LINES: &[&str] =
    &["lines_typed_of_any_text_are_read_and_written_as_the_same_or_refused"];
const SAVES: &[&str] = &["a_save_of_any_text_goes_on_and_is_saved_again_or_is_refused"];
const HEADS_OF_SAVES: &[&str] = &["a_head_of_any_bytes_is_read_or_left_unknown"];
const TAPES: &[&str] = &["a_tape_of_any_text_is_read_and_written_as_the_same_or_refused"];
const TESTS_OF_GAMES: &[&str] =
    &["a_test_of_any_text_plays_its_cases_within_their_bounds_or_is_refused"];
const RECORDS: &[&str] = &[
    "a_record_of_any_text_is_read_and_written_as_the_same_or_refused",
    "what_a_host_says_is_recorded_in_any_bytes_is_taken_whole_or_refused",
];
const DATA_TABLES: &[&str] = &["a_table_of_any_text_is_taken_whole_within_its_bounds_or_refused"];
const BINDINGS: &[&str] = &[
    "bindings_of_any_text_are_read_and_written_as_the_same_or_leave_all_as_it_was",
    "what_a_project_says_of_its_bindings_is_bound_and_said_as_the_same_or_refused",
];
const EDITOR_MEMORY: &[&str] =
    &["what_an_editor_remembers_in_any_text_is_read_and_written_as_the_same_or_refused"];
const EDITOR_LAYOUTS: &[&str] =
    &["a_layout_of_any_text_is_a_dock_of_each_pane_at_most_once_and_the_view_or_is_passed_over"];
const MESSAGES_OF_AN_AGENT: &[&str] = &[
    "a_message_of_any_bytes_is_one_request_on_one_line_or_refused",
    "what_any_message_changes_can_be_written_read_back_and_undone",
    "what_any_hands_or_looks_say_makes_a_tape_within_its_bounds_or_is_refused",
];
const EDITOR_UNSAVED: &[&str] =
    &["what_is_left_of_a_scene_in_any_text_is_read_and_written_as_the_same_or_refused"];
const FETCHED_BEFORE: &[&str] =
    &["where_what_was_fetched_lies_in_any_text_is_read_and_written_as_the_same_or_refused"];
const FOLLOWED: &[&str] =
    &["an_id_followed_into_any_scene_leaves_it_as_it_was_but_for_it_or_untouched"];
const CHECKED: &[&str] = &["a_folder_of_files_of_any_text_is_checked_and_told_the_same_each_time"];
const PADS: &[&str] = &["pads_of_any_text_are_read_and_written_as_the_same_or_refused"];
const SCRIPTS: &[&str] = &[
    "a_script_of_any_text_plays_within_its_bounds_or_is_refused",
    "what_a_script_quotes_and_takes_is_found_in_any_text",
    "a_mark_on_any_line_of_any_text_goes_to_one_of_its_lines_and_any_condition_is_read",
    "a_script_of_any_text_that_stands_at_its_lines_comes_to_what_it_would_have",
    "a_line_of_any_text_is_helped_and_run_on_a_world_within_its_bounds_or_refused",
    "a_tool_of_any_text_says_what_it_is_and_runs_within_its_bounds_or_is_refused",
];
const SCRIPTS_BEING_WRITTEN: &[&str] = &[
    "the_tokens_faults_and_names_of_any_text_lie_within_it",
    "what_is_offered_hinted_told_and_gone_to_in_any_text_lies_within_it",
];
const LIBRARIES_OF_OTHERS: &[&str] =
    &["a_library_of_any_bytes_is_mapped_and_read_within_itself_or_refused"];
const VERSIONS_OF_LIBRARIES: &[&str] =
    &["the_version_a_library_of_any_bytes_tells_is_found_within_it_and_narrowed_into_its_room"];
const FONTS: &[&str] = &["a_font_of_any_bytes_writes_words_or_is_refused"];
const WORDS: &[&str] = &["words_of_any_letters_are_shaped_gone_through_and_written_into"];
const MARKED_WORDS: &[&str] =
    &["words_marked_in_any_way_are_read_into_what_is_shown_and_what_is_told"];
const ROWS_AND_SHEETS: &[&str] = &["rows_grids_and_sheets_of_any_numbers_are_laid_out_and_drawn"];

const DATAGRAMS: &[&str] = &[
    "a_datagram_of_any_bytes_is_read_as_it_was_written_or_refused",
    "frames_of_any_bytes_keep_a_link_within_its_bounds",
    "an_endpoint_given_any_datagram_keeps_no_more_than_one_caller_of_it",
];
const LOBBIES: &[&str] =
    &["what_a_rendezvous_is_asked_and_told_in_any_bytes_is_read_as_it_was_written_or_refused"];
const KEYS: &[&str] = &["a_key_of_any_bytes_is_a_key_or_refused"];
const DIFFS: &[&str] = &["a_diff_of_any_two_files_gives_back_each_as_it_was_around_what_changed"];
const LOGS_OF_WHAT_IS_PUT_ASIDE: &[&str] =
    &["a_line_is_taken_out_of_any_log_of_what_is_put_aside_and_no_more"];
const REPORTS_OF_A_PUSH: &[&str] = &["what_a_remote_reports_of_any_push_is_read_whole_or_refused"];
const POINTERS_TO_LARGE_FILES: &[&str] =
    &["a_pointer_of_any_bytes_is_written_as_the_same_or_refused"];
const LOCKS: &[&str] =
    &["what_a_remote_says_of_locks_names_files_inside_the_repository_or_nothing"];
const LOCKS_HELD: &[&str] =
    &["what_is_kept_of_the_locks_held_names_files_inside_the_repository_or_is_not_read"];
const ANSWERS_ABOUT_LARGE_FILES: &[&str] =
    &["what_a_remote_answers_of_large_files_is_of_those_asked_for_or_refused"];
const WHERE_LARGE_FILES_ARE: &[&str] =
    &["where_large_files_are_said_to_be_in_any_bytes_is_a_safe_address_or_refused"];
const LISTS_OF_POLY_HAVEN: &[&str] = &[
    "what_poly_haven_lists_is_offers_that_make_sense_or_refused",
    "the_files_poly_haven_names_are_its_own_and_stay_in_their_folder_or_are_refused",
];
const LISTS_OF_AMBIENTCG: &[&str] = &["what_ambientcg_lists_is_offers_that_make_sense_or_refused"];
const ARCHIVES: &[&str] = &[
    "an_archive_of_any_bytes_is_unpacked_into_its_folder_alone_or_refused",
    "a_model_in_an_archive_of_any_bytes_is_unpacked_into_its_folder_alone_or_refused",
    "a_sky_in_an_archive_of_any_bytes_is_unpacked_under_its_own_name_or_refused",
];
const FILMS: &[&str] = &[
    "a_film_of_any_bytes_is_shown_or_refused",
    "a_sequence_of_any_bytes_is_read_or_refused",
    "the_pictures_of_any_bytes_are_told_to_a_card_soundly_or_not_at_all",
];
const TABLES_OF_WORDS: &[&str] = &["a_table_of_any_words_is_said_in_any_language_or_refused"];
const TABLES_WRITTEN_INTO: &[&str] = &[
    "a_table_of_any_words_is_written_into_and_says_that_too_or_refuses",
    "a_catalogue_of_any_text_is_read_and_written_as_the_same_and_brought_in_or_refused",
];
const CATALOGUES: &[&str] =
    &["a_catalogue_of_any_text_is_read_and_written_as_the_same_and_brought_in_or_refused"];
const VALUES_OF_WORDS: &[&str] =
    &["values_of_any_text_are_read_back_as_they_are_written_or_refused"];
const SUBTITLES: &[&str] = &["subtitles_of_any_text_are_read_and_written_as_the_same_or_refused"];

const DECODERS: &[(&str, Answer<'static, Why>)] = &[
    ("laurus-asset/src/aseprite/composed.rs", TriedBy(ASEPRITES)),
    ("laurus-asset/src/aseprite/scanned.rs", TriedBy(ASEPRITES)),
    ("laurus-asset/src/block.rs", TriedBy(TEXTURES)),
    (
        "laurus-asset/src/brought/beside.rs",
        TriedBy(PICTURES_BESIDE),
    ),
    (
        "laurus-asset/src/brought/drawn.rs",
        TriedBy(MATERIALS_OF_AN_OBJ),
    ),
    ("laurus-asset/src/cube.rs", TriedBy(GRADING_TABLES)),
    ("laurus-asset/src/dds.rs", TriedBy(TEXTURES)),
    ("laurus-asset/src/fbx.rs", TriedBy(FBXS)),
    ("laurus-asset/src/fbx/clips.rs", TriedBy(FBXS)),
    ("laurus-asset/src/fbx/walked.rs", TriedBy(FBXS)),
    ("laurus-asset/src/figure.rs", TriedBy(FIGURES)),
    ("laurus-asset/src/figure/drawn.rs", TriedBy(FIGURES)),
    ("laurus-asset/src/files.rs", TriedBy(STORED)),
    ("laurus-asset/src/folder.rs", TriedBy(NAMES_OF_FILES)),
    ("laurus-asset/src/gltf.rs", TriedBy(IMPORTS)),
    ("laurus-asset/src/gltf/data.rs", TriedBy(IMPORTS)),
    ("laurus-asset/src/gltf/folded.rs", TriedBy(FOLDED)),
    ("laurus-asset/src/gltf/pointed.rs", TriedBy(IMPORTS)),
    ("laurus-asset/src/gltf/squeezed.rs", TriedBy(SQUEEZED)),
    (
        "laurus-asset/src/gltf/squeezed/attributes.rs",
        TriedBy(SQUEEZED),
    ),
    (
        "laurus-asset/src/gltf/squeezed/sifted.rs",
        TriedBy(SQUEEZED),
    ),
    ("laurus-asset/src/ktx2.rs", TriedBy(KTX2S)),
    ("laurus-asset/src/ktx2/described.rs", TriedBy(KTX2S)),
    ("laurus-asset/src/ktx2/older.rs", TriedBy(KTX2S)),
    ("laurus-asset/src/library.rs", TriedBy(STORED)),
    ("laurus-asset/src/library/shelf.rs", TriedBy(STORED)),
    (
        "laurus-asset/src/library/sweep.rs",
        TriedBy(&["a_file_of_any_name_in_a_library_is_ours_only_as_we_name_them"]),
    ),
    ("laurus-asset/src/library/sounds.rs", TriedBy(KEPT_SOUNDS)),
    ("laurus-asset/src/loose_sheet.rs", TriedBy(LOOSE_SHEETS)),
    ("laurus-asset/src/model.rs", TriedBy(MODELS)),
    ("laurus-asset/src/model/pages.rs", TriedBy(PRESSED)),
    ("laurus-asset/src/pack.rs", TriedBy(STORED)),
    (
        "laurus-asset/src/pack/sealing.rs",
        LeftOut(ReadForTestsAlone),
    ),
    ("laurus-asset/src/pack/since.rs", LeftOut(AnyLettersWillDo)),
    ("laurus-asset/src/obj.rs", TriedBy(OBJS)),
    (
        "laurus-asset/src/obj/material.rs",
        TriedBy(MATERIALS_OF_AN_OBJ),
    ),
    ("laurus-asset/src/obj/scanned.rs", TriedBy(OBJS)),
    ("laurus-asset/src/packed.rs", TriedBy(STORED)),
    ("laurus-asset/src/panorama/kept.rs", TriedBy(STORED)),
    ("laurus-asset/src/panorama/openexr.rs", TriedBy(OPENEXRS)),
    ("laurus-asset/src/panorama/radiance.rs", TriedBy(RADIANCES)),
    (
        "laurus-asset/src/panorama/shared_exponent.rs",
        LeftOut(ReadForTestsAlone),
    ),
    (
        "laurus-asset/src/photometry.rs",
        TriedBy(&["an_ies_file_of_any_text_is_a_lamp_that_gives_finite_light_or_refused"]),
    ),
    ("laurus-asset/src/picture.rs", TriedBy(PICTURES)),
    ("laurus-asset/src/picture/profile.rs", TriedBy(PROFILES)),
    ("laurus-asset/src/picture/told.rs", TriedBy(PICTURES)),
    ("laurus-asset/src/pressed.rs", TriedBy(PRESSED)),
    ("laurus-asset/src/rig.rs", TriedBy(MODELS)),
    ("laurus-asset/src/stored.rs", TriedBy(STORED)),
    ("laurus-asset/src/tailored.rs", TriedBy(TAILORED)),
    (
        "laurus-asset/src/terrain/heights.rs",
        TriedBy(&["heights_of_any_bytes_are_ground_or_refused"]),
    ),
    ("laurus-asset/src/texture.rs", TriedBy(SIDES)),
    (
        "laurus-asset/src/texture/apart.rs",
        TriedBy(TEXTURES_BY_LEVELS),
    ),
    ("laurus-asset/src/tidied.rs", LeftOut(MadeByUsInMemory)),
    ("laurus-asset/src/worked.rs", TriedBy(STORED)),
    ("laurus-audio/src/clip.rs", TriedBy(SOUNDS)),
    ("laurus-audio/src/desk.rs", TriedBy(SOUNDS)),
    ("laurus-audio/src/guarded.rs", TriedBy(SOUNDS)),
    ("laurus-core/src/beside.rs", TriedBy(MODELS)),
    ("laurus-core/src/corner.rs", TriedBy(MODELS)),
    ("laurus-core/src/hold.rs", TriedBy(MODELS)),
    (
        "laurus-evdev/src/feeler.rs",
        TriedBy(&["how_a_pad_moved_by_any_numbers_is_told_in_finite_ones"]),
    ),
    ("laurus-evdev/src/kin.rs", LeftOut(GivenByTheSystem)),
    ("laurus-evdev/src/lamp.rs", TriedBy(LAMPS)),
    ("laurus-evdev/src/pads.rs", LeftOut(GivenByTheSystem)),
    ("laurus-editor/src/asked.rs", LeftOut(GivenByThePerson)),
    (
        "laurus-editor/src/bringing/copying.rs",
        LeftOut(AnyLettersWillDo),
    ),
    (
        "laurus-editor/src/bringing/copying/gathering.rs",
        TriedBy(MATERIALS),
    ),
    ("laurus-editor/src/document.rs", LeftOut(AnyLettersWillDo)),
    (
        "laurus-editor/src/document/copying.rs",
        TriedBy(COPIED_PARTS),
    ),
    (
        "laurus-editor/src/document/cutting.rs",
        LeftOut(CheckedByWhoeverHandsItOver),
    ),
    (
        "laurus-editor/src/document/made_files.rs",
        LeftOut(AnyLettersWillDo),
    ),
    (
        "laurus-editor/src/document/own_files.rs",
        TriedBy(OWN_FILES),
    ),
    ("laurus-editor/src/bar.rs", LeftOut(GivenByThePerson)),
    ("laurus-editor/src/bench.rs", LeftOut(AnyLettersWillDo)),
    ("laurus-editor/src/doubling.rs", LeftOut(AnyLettersWillDo)),
    ("laurus-editor/src/fetching/landing.rs", TriedBy(PICTURES)),
    (
        "laurus-editor/src/fetching/lent.rs",
        TriedBy(FETCHED_BEFORE),
    ),
    ("laurus-editor/src/files.rs", TriedBy(MATERIALS)),
    ("laurus-editor/src/scripts/elsewhere.rs", TriedBy(SCRIPTS)),
    (
        "laurus-editor/src/scripts/lines.rs",
        LeftOut(GivenByThePerson),
    ),
    (
        "laurus-editor/src/scripts/slang.rs",
        TriedBy(&["what_is_coloured_offered_and_told_in_the_text_of_any_surface_lies_within_it"]),
    ),
    ("laurus-editor/src/filing.rs", LeftOut(AnyLettersWillDo)),
    ("laurus-editor/src/following.rs", TriedBy(FOLLOWED)),
    ("laurus-editor/src/hub/album.rs", TriedBy(PICTURES)),
    ("laurus-editor/src/layout.rs", TriedBy(EDITOR_LAYOUTS)),
    ("laurus-editor/src/log.rs", LeftOut(GivenByThePerson)),
    (
        "laurus-editor/src/looking_back.rs",
        LeftOut(GivenByThePerson),
    ),
    (
        "laurus-editor/src/mcp/changing.rs",
        TriedBy(MESSAGES_OF_AN_AGENT),
    ),
    (
        "laurus-editor/src/mcp/telling.rs",
        TriedBy(MESSAGES_OF_AN_AGENT),
    ),
    ("laurus-editor/src/mcp/tools.rs", LeftOut(MadeByUsInMemory)),
    (
        "laurus-editor/src/mcp/wire.rs",
        TriedBy(MESSAGES_OF_AN_AGENT),
    ),
    ("laurus-editor/src/memory.rs", TriedBy(EDITOR_MEMORY)),
    ("laurus-editor/src/over_a_game.rs", TriedBy(MATERIALS)),
    (
        "laurus-editor/src/panels/nodes/pictured.rs",
        TriedBy(PICTURES),
    ),
    ("laurus-editor/src/panels/packs.rs", TriedBy(PICTURES)),
    (
        "laurus-editor/src/panels/shaping.rs",
        LeftOut(GivenByThePerson),
    ),
    (
        "laurus-editor/src/panels/story/trying.rs",
        LeftOut(GivenByThePerson),
    ),
    ("laurus-editor/src/panels/tiling.rs", TriedBy(PICTURES)),
    ("laurus-editor/src/pictured.rs", TriedBy(PICTURES)),
    (
        "laurus-editor/src/panels/tree.rs",
        LeftOut(MadeByUsInMemory),
    ),
    (
        "laurus-editor/src/scripts/tab.rs",
        TriedBy(SCRIPTS_BEING_WRITTEN),
    ),
    ("laurus-editor/src/settings.rs", LeftOut(GivenByThePerson)),
    (
        "laurus-editor/src/tiling.rs",
        LeftOut(CheckedByWhoeverHandsItOver),
    ),
    ("laurus-editor/src/trash.rs", LeftOut(AnyLettersWillDo)),
    ("laurus-editor/src/unsaved.rs", TriedBy(EDITOR_UNSAVED)),
    (
        "laurus-editor/src/versions/as_scene.rs",
        TriedBy(VERSIONS_OF_A_SCENE),
    ),
    (
        "laurus-editor/src/versions/reconciled.rs",
        TriedBy(VERSIONS_OF_A_SCENE),
    ),
    ("laurus-fetch/src/again.rs", LeftOut(VouchedForByItsDigest)),
    (
        "laurus-fetch/src/ambient_cg.rs",
        TriedBy(LISTS_OF_AMBIENTCG),
    ),
    ("laurus-fetch/src/archive.rs", TriedBy(ARCHIVES)),
    ("laurus-fetch/src/lib.rs", TriedBy(LISTS_OF_POLY_HAVEN)),
    (
        "laurus-fetch/src/poly_haven.rs",
        TriedBy(LISTS_OF_POLY_HAVEN),
    ),
    ("laurus-fetch/src/staging.rs", TriedBy(ARCHIVES)),
    ("laurus-git/src/branches.rs", LeftOut(AnyLettersWillDo)),
    ("laurus-git/src/committing.rs", LeftOut(AnyLettersWillDo)),
    ("laurus-git/src/diff.rs", TriedBy(DIFFS)),
    ("laurus-git/src/large.rs", TriedBy(POINTERS_TO_LARGE_FILES)),
    (
        "laurus-git/src/large/batch.rs",
        TriedBy(ANSWERS_ABOUT_LARGE_FILES),
    ),
    (
        "laurus-git/src/large/carrying.rs",
        LeftOut(VouchedForByItsDigest),
    ),
    (
        "laurus-git/src/large/door.rs",
        TriedBy(WHERE_LARGE_FILES_ARE),
    ),
    ("laurus-git/src/large/lockable.rs", TriedBy(LOCKS_HELD)),
    ("laurus-git/src/large/locks.rs", TriedBy(LOCKS)),
    (
        "laurus-git/src/large/pointer.rs",
        TriedBy(POINTERS_TO_LARGE_FILES),
    ),
    (
        "laurus-git/src/large/reach.rs",
        LeftOut(VouchedForByItsDigest),
    ),
    (
        "laurus-git/src/large/store.rs",
        LeftOut(VouchedForByItsDigest),
    ),
    ("laurus-git/src/merging.rs", LeftOut(AnyLettersWillDo)),
    ("laurus-git/src/pushing.rs", TriedBy(REPORTS_OF_A_PUSH)),
    (
        "laurus-git/src/stashing.rs",
        TriedBy(LOGS_OF_WHAT_IS_PUT_ASIDE),
    ),
    ("laurus-git/src/web.rs", LeftOut(GivenByThePerson)),
    ("laurus-input/src/named.rs", TriedBy(PADS)),
    ("laurus-input/src/source.rs", TriedBy(BINDINGS)),
    ("laurus-input/src/written.rs", TriedBy(BINDINGS)),
    ("laurus-interface/src/faces.rs", TriedBy(FONTS)),
    ("laurus-interface/src/laid.rs", TriedBy(ROWS_AND_SHEETS)),
    ("laurus-interface/src/pictures.rs", TriedBy(ROWS_AND_SHEETS)),
    ("laurus-net/src/endpoint.rs", TriedBy(DATAGRAMS)),
    ("laurus-net/src/conditions.rs", LeftOut(GivenByThePerson)),
    ("laurus-net/src/key.rs", TriedBy(KEYS)),
    ("laurus-net/src/link.rs", TriedBy(DATAGRAMS)),
    ("laurus-net/src/lobby.rs", TriedBy(LOBBIES)),
    ("laurus-net/src/wire.rs", TriedBy(DATAGRAMS)),
    ("laurus-interface/src/pen.rs", TriedBy(FONTS)),
    ("laurus-interface/src/marked.rs", TriedBy(MARKED_WORDS)),
    (
        "laurus-interface/src/speech/given.rs",
        TriedBy(VALUES_OF_WORDS),
    ),
    (
        "laurus-interface/src/speech/gettext.rs",
        TriedBy(CATALOGUES),
    ),
    (
        "laurus-interface/src/speech/language.rs",
        TriedBy(TABLES_OF_WORDS),
    ),
    (
        "laurus-interface/src/speech/vocabulary.rs",
        TriedBy(TABLES_OF_WORDS),
    ),
    (
        "laurus-interface/src/speech/vocabulary/amended.rs",
        TriedBy(TABLES_WRITTEN_INTO),
    ),
    ("laurus-interface/src/typed.rs", TriedBy(WORDS)),
    ("laurus-pe/src/image.rs", TriedBy(LIBRARIES_OF_OTHERS)),
    ("laurus-pe/src/module.rs", TriedBy(LIBRARIES_OF_OTHERS)),
    (
        "laurus-pe/src/shim/d3d12.rs",
        LeftOut(VouchedForByItsDigest),
    ),
    (
        "laurus-pe/src/shim/kernel32.rs",
        LeftOut(VouchedForByItsDigest),
    ),
    (
        "laurus-pe/src/shim/printf.rs",
        LeftOut(VouchedForByItsDigest),
    ),
    (
        "laurus-pe/src/shim/stdio.rs",
        LeftOut(VouchedForByItsDigest),
    ),
    (
        "laurus-pe/src/shim/version.rs",
        TriedBy(VERSIONS_OF_LIBRARIES),
    ),
    ("laurus-pe/src/teb.rs", LeftOut(VouchedForByItsDigest)),
    ("laurus-physics/src/vehicles/engine.rs", TriedBy(SCENES)),
    (
        "laurus-pipewire/src/microphone.rs",
        LeftOut(GivenByTheSystem),
    ),
    ("laurus-pipewire/src/sink.rs", LeftOut(GivenByTheSystem)),
    ("laurus-pipewire/src/ways.rs", LeftOut(GivenByTheSystem)),
    ("laurus-pipewire/src/worn.rs", LeftOut(GivenByTheSystem)),
    ("laurus-platform/src/key.rs", TriedBy(BINDINGS)),
    ("laurus-platform/src/pad.rs", TriedBy(PADS)),
    (
        "laurus-render/src/bodies.rs",
        LeftOut(CheckedByWhoeverHandsItOver),
    ),
    (
        "laurus-render/src/clustered.rs",
        LeftOut(CheckedByWhoeverHandsItOver),
    ),
    ("laurus-render/src/coded.rs", LeftOut(MadeByOurBuild)),
    ("laurus-render/src/projector.rs", TriedBy(FILMS)),
    ("laurus-runtime/src/bindings.rs", TriedBy(BINDINGS)),
    ("laurus-runtime/src/cloths/lying.rs", TriedBy(SAVES)),
    ("laurus-runtime/src/console/typed.rs", TriedBy(TYPED_LINES)),
    ("laurus-runtime/src/archive.rs", LeftOut(AnyLettersWillDo)),
    ("laurus-runtime/src/counted.rs", LeftOut(GivenByTheSystem)),
    ("laurus-runtime/src/crashes.rs", TriedBy(MARKS)),
    ("laurus-runtime/src/entry.rs", LeftOut(AnyLettersWillDo)),
    ("laurus-runtime/src/export.rs", LeftOut(AnyLettersWillDo)),
    ("laurus-runtime/src/gathered.rs", TriedBy(SCENES)),
    ("laurus-runtime/src/interface.rs", TriedBy(FONTS)),
    ("laurus-runtime/src/materials.rs", TriedBy(MATERIALS)),
    ("laurus-runtime/src/named/tables.rs", TriedBy(CHECKED)),
    ("laurus-runtime/src/particles/brought.rs", TriedBy(EFFECTS)),
    ("laurus-runtime/src/program.rs", TriedBy(PROGRAMS)),
    ("laurus-runtime/src/mods/chosen.rs", TriedBy(MODS_CHOSEN)),
    ("laurus-runtime/src/mods/found.rs", TriedBy(MANIFESTS)),
    ("laurus-runtime/src/mods/making.rs", TriedBy(ALTERED)),
    ("laurus-runtime/src/mods/reckoned.rs", TriedBy(ALTERED)),
    ("laurus-runtime/src/models/made.rs", TriedBy(MADE_CLIPS)),
    (
        "laurus-runtime/src/lips/families.rs",
        TriedBy(&["shapes_of_any_names_said_in_any_words_are_weighed_soundly_or_do_not_speak"]),
    ),
    (
        "laurus-runtime/src/motion/condition.rs",
        TriedBy(&["a_condition_of_any_text_is_read_and_written_as_the_same_or_refused"]),
    ),
    (
        "laurus-runtime/src/interface/pictures.rs",
        TriedBy(PICTURES),
    ),
    (
        "laurus-runtime/src/navigation/costs.rs",
        TriedBy(&["what_ground_costs_in_any_text_is_told_line_by_line_and_read_back_as_the_same"]),
    ),
    ("laurus-runtime/src/net.rs", LeftOut(AnyLettersWillDo)),
    ("laurus-runtime/src/samples.rs", LeftOut(MadeByOurBuild)),
    (
        "laurus-runtime/src/net/files.rs",
        TriedBy(&[
            "what_the_files_of_another_hold_in_any_bytes_is_read_back_or_refused",
            "a_scene_a_host_names_by_any_text_is_found_inside_the_project_or_refused",
        ]),
    ),
    (
        "laurus-runtime/src/net/with_others.rs",
        TriedBy(&["whom_one_joins_of_any_text_is_somebody_told_again_the_same_or_refused"]),
    ),
    (
        "laurus-runtime/src/net/following.rs",
        TriedBy(&["what_a_host_tells_in_any_bytes_is_followed_or_refused"]),
    ),
    (
        "laurus-runtime/src/net/going.rs",
        TriedBy(&[
            "where_a_host_says_it_has_gone_in_any_bytes_is_read_back_or_refused",
            "where_one_who_joined_says_they_stand_in_any_bytes_is_read_back_or_refused",
        ]),
    ),
    (
        "laurus-runtime/src/net/greeting.rs",
        TriedBy(&["a_greeting_of_any_bytes_is_as_ours_or_told_apart"]),
    ),
    (
        "laurus-runtime/src/net/input.rs",
        TriedBy(&[
            "the_steps_one_who_joined_took_in_any_bytes_are_read_back_or_refused",
            "a_seat_a_host_tells_in_any_bytes_is_read_back_or_refused",
        ]),
    ),
    (
        "laurus-runtime/src/net/driven.rs",
        TriedBy(&["how_a_host_says_others_drive_in_any_bytes_is_read_back_or_refused"]),
    ),
    (
        "laurus-runtime/src/net/rolls.rs",
        TriedBy(&["which_cutscenes_a_host_says_roll_in_any_bytes_is_read_back_or_refused"]),
    ),
    (
        "laurus-runtime/src/net/cut_to.rs",
        TriedBy(&["which_views_a_host_says_are_cut_to_in_any_bytes_are_read_back_or_refused"]),
    ),
    (
        "laurus-runtime/src/net/talk.rs",
        TriedBy(&[
            "what_one_says_in_any_bytes_is_read_back_or_refused",
            "who_a_host_says_plays_in_any_bytes_is_read_back_or_refused",
        ]),
    ),
    (
        "laurus-runtime/src/net/jolted.rs",
        TriedBy(&["what_a_host_says_jolts_the_view_in_any_bytes_is_read_back_or_refused"]),
    ),
    (
        "laurus-runtime/src/net/trodden.rs",
        TriedBy(&["what_a_host_says_is_trodden_into_snow_in_any_bytes_is_read_back_or_refused"]),
    ),
    (
        "laurus-runtime/src/net/voiced.rs",
        TriedBy(&[
            "the_languages_voices_are_said_to_be_heard_in_are_read_back_from_any_bytes_or_refused",
        ]),
    ),
    (
        "laurus-runtime/src/net/stood.rs",
        TriedBy(&["where_a_host_says_one_stands_in_any_bytes_is_read_back_or_refused"]),
    ),
    (
        "laurus-runtime/src/net/limbs.rs",
        TriedBy(&["how_a_host_says_figures_lie_in_any_bytes_is_read_back_or_refused"]),
    ),
    (
        "laurus-runtime/src/net/moves.rs",
        TriedBy(&["what_a_host_says_moves_in_any_bytes_is_read_back_or_refused"]),
    ),
    (
        "laurus-runtime/src/net/tides.rs",
        TriedBy(&["how_far_a_host_says_its_sea_has_come_in_any_bytes_is_read_back_or_refused"]),
    ),
    ("laurus-runtime/src/lights.rs", TriedBy(SAVES)),
    ("laurus-runtime/src/packs.rs", TriedBy(MANIFESTS)),
    ("laurus-runtime/src/pads.rs", TriedBy(PADS)),
    ("laurus-runtime/src/prefabs.rs", TriedBy(SCENES)),
    ("laurus-runtime/src/preferences.rs", TriedBy(PREFERENCES)),
    ("laurus-runtime/src/project.rs", TriedBy(PROJECTS)),
    ("laurus-runtime/src/project_tables.rs", TriedBy(DATA_TABLES)),
    ("laurus-runtime/src/record.rs", TriedBy(RECORDS)),
    ("laurus-runtime/src/regions.rs", TriedBy(SAVES)),
    ("laurus-runtime/src/rehearsal.rs", TriedBy(TESTS_OF_GAMES)),
    ("laurus-runtime/src/rehearsal/reached.rs", TriedBy(SCRIPTS)),
    (
        "laurus-runtime/src/rehearsal/side_by_side.rs",
        LeftOut(GivenByTheSystem),
    ),
    ("laurus-runtime/src/rehearsal/tape.rs", TriedBy(TAPES)),
    ("laurus-runtime/src/roots.rs", TriedBy(NAMES_OF_FILES)),
    ("laurus-runtime/src/saves.rs", TriedBy(SAVES)),
    ("laurus-runtime/src/saves/before.rs", TriedBy(SAVES)),
    ("laurus-runtime/src/saves/called.rs", TriedBy(SAVES)),
    ("laurus-runtime/src/saves/head.rs", TriedBy(HEADS_OF_SAVES)),
    (
        "laurus-runtime/src/shared_values.rs",
        TriedBy(SHARED_VALUES),
    ),
    ("laurus-runtime/src/scripts.rs", TriedBy(SCRIPTS)),
    ("laurus-runtime/src/settings.rs", TriedBy(PREFERENCES)),
    ("laurus-runtime/src/speech.rs", TriedBy(TABLES_OF_WORDS)),
    ("laurus-runtime/src/speech/tables.rs", TriedBy(CATALOGUES)),
    (
        "laurus-runtime/src/speech/tables/gathering.rs",
        TriedBy(CHECKED),
    ),
    (
        "laurus-runtime/src/stories/files.rs",
        TriedBy(&[STORIES[0], CASTS[0]]),
    ),
    ("laurus-runtime/src/subtitles.rs", TriedBy(SUBTITLES)),
    ("laurus-runtime/src/sums.rs", LeftOut(AnyLettersWillDo)),
    (
        "laurus-runtime/src/upscaling.rs",
        TriedBy(LIBRARIES_OF_OTHERS),
    ),
    ("laurus-runtime/src/uses.rs", TriedBy(CHECKED)),
    ("laurus-runtime/src/uses/asking.rs", TriedBy(CHECKED)),
    ("laurus-runtime/src/uses/brought.rs", TriedBy(CHECKED)),
    ("laurus-runtime/src/uses/made.rs", TriedBy(CHECKED)),
    ("laurus-runtime/src/uses/pictures.rs", TriedBy(CHECKED)),
    ("laurus-runtime/src/uses/placed.rs", TriedBy(CHECKED)),
    ("laurus-runtime/src/uses/read.rs", TriedBy(CHECKED)),
    ("laurus-scene/src/altered.rs", TriedBy(ALTERED)),
    ("laurus-scene/src/any_of.rs", TriedBy(FILES_A_LINE_EACH)),
    ("laurus-scene/src/changes.rs", TriedBy(SCENES)),
    ("laurus-scene/src/copied.rs", TriedBy(COPIED_PARTS)),
    ("laurus-scene/src/clips.rs", TriedBy(CLIPS)),
    ("laurus-scene/src/cycles.rs", TriedBy(CYCLES)),
    ("laurus-scene/src/feels.rs", TriedBy(FEELS)),
    ("laurus-scene/src/runs.rs", TriedBy(FEELS)),
    ("laurus-scene/src/form.rs", TriedBy(TELLINGS)),
    ("laurus-scene/src/header.rs", TriedBy(SCENES)),
    ("laurus-scene/src/keys.rs", TriedBy(KEYS_OF_LANES)),
    ("laurus-scene/src/made_clip.rs", TriedBy(MADE_CLIPS)),
    ("laurus-scene/src/effect.rs", TriedBy(EFFECTS)),
    ("laurus-scene/src/manifest.rs", TriedBy(MANIFESTS)),
    ("laurus-scene/src/material.rs", TriedBy(MATERIALS)),
    ("laurus-scene/src/nodes.rs", TriedBy(NODES)),
    ("laurus-scene/src/nodes/edited.rs", TriedBy(NODES)),
    (
        "laurus-scene/src/nodes/untold/made/properties.rs",
        TriedBy(SLANG),
    ),
    ("laurus-scene/src/nodes/untold/read.rs", TriedBy(SLANG)),
    ("laurus-scene/src/packed.rs", TriedBy(TELLINGS)),
    ("laurus-scene/src/part.rs", TriedBy(SCENES)),
    ("laurus-scene/src/prefab.rs", TriedBy(SCENES)),
    ("laurus-scene/src/project.rs", TriedBy(PROJECTS)),
    ("laurus-scene/src/release.rs", TriedBy(MANIFESTS)),
    ("laurus-scene/src/registry.rs", TriedBy(SCENES)),
    ("laurus-scene/src/rewritten.rs", TriedBy(SCENES)),
    ("laurus-scene/src/scene.rs", TriedBy(SCENES)),
    ("laurus-scene/src/spelt.rs", TriedBy(SCENES)),
    ("laurus-scene/src/kinds.rs", TriedBy(KINDS)),
    ("laurus-scene/src/shared.rs", TriedBy(SHARED_VALUES)),
    ("laurus-scene/src/shapes.rs", TriedBy(SHAPES)),
    ("laurus-scene/src/story.rs", TriedBy(STORIES)),
    ("laurus-scene/src/story/cast.rs", TriedBy(CASTS)),
    (
        "laurus-scene/src/story/fields.rs",
        TriedBy(&[STORIES[0], CASTS[0]]),
    ),
    ("laurus-scene/src/story/merged.rs", TriedBy(MERGED_STORIES)),
    ("laurus-scene/src/tiles.rs", TriedBy(TILES)),
    ("laurus-scene/src/tiles/laid.rs", TriedBy(TILES)),
    ("laurus-scene/src/value.rs", TriedBy(SCENES)),
    ("laurus-scene/src/wire.rs", TriedBy(TELLINGS)),
    ("laurus-script/src/changing.rs", TriedBy(SCRIPTS)),
    ("laurus-script/src/said.rs", TriedBy(SCRIPTS)),
    ("laurus-script/src/script.rs", TriedBy(SCRIPTS)),
    ("laurus-script/src/tongue.rs", TriedBy(SCRIPTS)),
    ("laurus-shader/src/build.rs", LeftOut(MadeByOurBuild)),
    (
        "laurus-shader/src/desk.rs",
        TriedBy(&[
            "whatever_a_compiler_says_is_a_few_messages_each_about_a_file_of_the_project_or_none",
        ]),
    ),
    (
        "laurus-shader/src/gathered.rs",
        TriedBy(&["a_text_of_any_words_brings_in_what_lies_in_its_project_or_is_refused"]),
    ),
    (
        "laurus-runtime/src/workshop.rs",
        TriedBy(&["a_text_of_any_words_brings_in_what_lies_in_its_project_or_is_refused"]),
    ),
    (
        "laurus-shader/src/property.rs",
        TriedBy(&["a_reflection_of_any_text_is_properties_each_within_its_range_or_refused"]),
    ),
    ("laurus-shader/src/kept.rs", LeftOut(MadeByOurBuild)),
    ("laurus-shader/src/slangc.rs", LeftOut(MadeByOurBuild)),
    ("laurus-shader/src/spirv.rs", LeftOut(MadeByOurBuild)),
    ("laurus-video/src/decoding.rs", TriedBy(FILMS)),
    ("laurus-video/src/pictures.rs", TriedBy(FILMS)),
    ("laurus-video/src/reading.rs", TriedBy(FILMS)),
    ("laurus-video/src/sequence.rs", TriedBy(FILMS)),
    ("laurus-video/src/subtitles.rs", TriedBy(SUBTITLES)),
    (
        "laurus-vk/src/code/words.rs",
        TriedBy(&["code_of_any_words_is_refused_or_joins_into_a_whole"]),
    ),
    (
        "laurus-vk/src/compiled.rs",
        TriedBy(&["pipelines_stored_as_any_bytes_are_what_was_written_or_compiled_again"]),
    ),
    ("laurus-vk/src/shader.rs", LeftOut(MadeByOurBuild)),
    (
        "laurus-vk/src/upscaler/dlss.rs",
        LeftOut(VouchedForByItsDigest),
    ),
    (
        "laurus-vk/src/upscaler/fsr.rs",
        LeftOut(VouchedForByItsDigest),
    ),
    (
        "laurus-vk/src/upscaler/generator.rs",
        LeftOut(VouchedForByItsDigest),
    ),
    (
        "laurus-vk/src/upscaler/xess.rs",
        LeftOut(VouchedForByItsDigest),
    ),
    ("laurus-wayland/src/clipboard.rs", LeftOut(AnyLettersWillDo)),
    (
        "laurus-wayland/src/described.rs",
        TriedBy(&["a_display_told_in_any_numbers_is_described_soundly_or_not_at_all"]),
    ),
    (
        "laurus-wayland/src/typing.rs",
        TriedBy(&["a_keymap_of_any_bytes_types_letters_or_is_refused"]),
    ),
    (
        "laurus-wayland/src/uris.rs",
        TriedBy(&["files_listed_in_any_bytes_are_paths_from_the_root"]),
    ),
    ("laurus/src/asked.rs", LeftOut(GivenByThePerson)),
    ("laurus/src/log.rs", LeftOut(GivenByThePerson)),
];

fn is_looked_at(within: &Path) -> bool {
    let mut parts = within.iter();

    let is_of_a_crate_looked_at = parts
        .next()
        .is_some_and(|name| !LEFT_OUT.iter().any(|left_out| name == *left_out));

    is_of_a_crate_looked_at
        && parts.next().is_some_and(|folder| folder == "src")
        && within
            .extension()
            .is_some_and(|extension| extension == "rs")
}

fn written() -> (BTreeMap<String, bool>, BTreeSet<String>) {
    let crates = crate::root().join("crates");
    let files = xtask::source::files_under(std::slice::from_ref(&crates), &NOT_SOURCE)
        .expect("a readable workspace");
    let mut reading_by_file = BTreeMap::new();
    let mut targets = BTreeSet::new();

    for path in files {
        let within = path.strip_prefix(&crates).expect("a file of the crates");

        if !is_looked_at(within) {
            continue;
        }

        let source = xtask::source::read(&path).expect("a readable source");

        if holds_targets(within) {
            targets.extend(targets_in(&source));
        }

        if !is_of_tests(within) {
            reading_by_file.insert(within.display().to_string(), reads(&source));
        }
    }

    (reading_by_file, targets)
}

fn files(reading: &[(&str, bool)]) -> BTreeMap<String, bool> {
    reading
        .iter()
        .map(|(file, reads)| ((*file).to_owned(), *reads))
        .collect()
}

#[test]
fn every_decoder_is_given_broken_input_or_is_left_out_for_a_reason() {
    let (reading_by_file, targets) = written();

    let found: Vec<String> = slips(&reading_by_file, &targets, DECODERS)
        .iter()
        .map(ToString::to_string)
        .collect();

    assert!(!targets.is_empty(), "no target was found in the source");
    assert!(
        found.is_empty(),
        "what reads and what is tried disagree:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_new_decoder_nothing_tries_is_reported() {
    let listed: &[(&str, Answer<'_, Why>)] = &[("a/src/old.rs", LeftOut(GivenByThePerson))];

    let found = slips(
        &files(&[
            ("a/src/new.rs", true),
            ("a/src/old.rs", true),
            ("a/src/other.rs", false),
        ]),
        &BTreeSet::new(),
        listed,
    );

    assert_eq!(
        found,
        [Slip::Untried {
            file: "a/src/new.rs".to_owned()
        }]
    );
}

#[test]
fn a_list_that_names_what_is_gone_is_reported() {
    let listed: &[(&str, Answer<'_, Why>)] = &[
        ("a/src/gone.rs", TriedBy(&["a_text_is_read"])),
        ("a/src/quiet.rs", LeftOut(GivenByThePerson)),
        (
            "a/src/text.rs",
            TriedBy(&["a_text_is_read", "a_word_is_read"]),
        ),
    ];
    let targets = ["a_number_is_read", "a_text_is_read"].map(str::to_owned);

    let found = slips(
        &files(&[("a/src/quiet.rs", false), ("a/src/text.rs", true)]),
        &targets.into(),
        listed,
    );

    assert_eq!(
        found,
        [
            Slip::Gone {
                file: "a/src/gone.rs".to_owned()
            },
            Slip::LeftOutThoughItReadsNothing {
                file: "a/src/quiet.rs".to_owned()
            },
            Slip::NoSuchTarget {
                file: "a/src/text.rs".to_owned(),
                target: "a_word_is_read".to_owned()
            },
            Slip::TargetOfNothing {
                target: "a_number_is_read".to_owned()
            },
        ]
    );
}

#[test]
fn a_decoder_is_told_by_what_it_calls_outside_its_tests() {
    let only_tested = "fn writes() {}\n\n#[cfg(test)]\nmod tests {\n    fs::read(path);\n}\n";
    let declared_first = "#[cfg(test)]\nmod tests;\n\nfn reads() {\n    fs::read(path);\n}\n";

    assert!(reads("let table: Table = text.parse().map_err(refused)?;"));
    assert!(reads(declared_first));
    assert!(!reads(only_tested));
    assert!(!reads(
        "fn writes(number: u32) -> [u8; 4] {\n    number.to_le_bytes()\n}\n"
    ));
}

#[test]
fn a_target_is_a_test_that_is_given_inputs() {
    let source = "\
#[test]
fn a_text_is_read() {
    over(SEEDS).texts(|text| Verdict::of(&read(text)));
}

#[test]
fn a_fixture_is_whole() {
    assert!(whole(FIXTURE));
}

#[test]
fn bytes_are_read() {
    Fuzzer::of_bytes([SEED])
        .each(|bytes| Verdict::of(&read(bytes)));
}
";

    assert_eq!(
        targets_in(source),
        ["a_text_is_read", "bytes_are_read"]
            .map(str::to_owned)
            .into()
    );
}

#[test]
fn the_tests_of_a_module_are_told_by_where_they_are() {
    for path in ["a/src/fuzzed.rs", "a/src/fuzzed/small.rs"] {
        assert!(holds_targets(Path::new(path)) && is_of_tests(Path::new(path)));
    }

    assert!(is_of_tests(Path::new("a/src/text/tests.rs")));
    assert!(!holds_targets(Path::new("a/src/text/tests.rs")));
    assert!(!is_of_tests(Path::new("a/src/text.rs")));
}
