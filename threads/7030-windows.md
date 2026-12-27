# Windows CI of #7030 at 6e02eac2c (test 4/4): messages
failures:

---- tests::import_move::a_change_under_way_when_the_worker_reaches_its_original_is_waited_for stdout ----

thread 'tests::import_move::a_change_under_way_when_the_worker_reaches_its_original_is_waited_for' (972) panicked at crates/engine/src/tests/import_move.rs:2069:5:
assertion `left == right` failed: ["another photo in the library uses it now: the original stays; the photo uses the copy at C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-under-way-3140\\out\\b.png", "the photo was undone, removed or relinked in the library: the original stays; the photo uses the copy at C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-under-way-3140\\out\\a.png"]
  left: (0, 2)
 right: (1, 1)

---- tests::import_move::a_file_named_like_an_original_with_its_size_and_time_keeps_it stdout ----

thread 'tests::import_move::a_file_named_like_an_original_with_its_size_and_time_keeps_it' (3476) panicked at crates/engine/src/tests/import_move.rs:1760:5:
assertion `left == right` failed: ["another photo in the library uses it now: the original stays; the photo uses the copy at C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-alias-mount-3140\\out\\a.png", "another photo in the library uses it now: the original stays; the photo uses the copy at C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-alias-mount-3140\\out\\b.png"]
  left: (0, 2)
 right: (1, 1)

---- tests::import_move::a_later_batch_that_restores_or_promotes_goes_in_and_keeps_no_original stdout ----

thread 'tests::import_move::a_later_batch_that_restores_or_promotes_goes_in_and_keeps_no_original' (6372) panicked at crates/engine/src/tests/import_move.rs:1220:9:
the worker never reached the unlink: (0, ["another photo in the library uses it now: the original stays; the photo uses the copy at C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-later-restore-3140\\out\\a.png", "another photo in the library uses it now: the original stays; the photo uses the copy at C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-later-restore-3140\\out\\b.png"])

---- tests::import_move::a_move_run_in_place_keeps_an_original_whose_name_a_change_under_way_reserved stdout ----

thread 'tests::import_move::a_move_run_in_place_keeps_an_original_whose_name_a_change_under_way_reserved' (5940) panicked at crates/engine/src/tests/import_move.rs:2114:112:
called `Result::unwrap()` on an `Err` value: BadParams { cmd: "photo.trashFiles", msg: "moving files to the Trash is not available here yet: nothing was changed" }

---- tests::import_move::a_photo_relinked_before_the_move_worker_keeps_its_original stdout ----

thread 'tests::import_move::a_photo_relinked_before_the_move_worker_keeps_its_original' (6056) panicked at crates/engine/src/tests/import_move.rs:1379:5:
assertion `left == right` failed: ["the photo was undone, removed or relinked in the library: the original stays; the photo uses the copy at C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-relinked-3140\\out\\a.png", "another photo in the library uses it now: the original stays; the photo uses the copy at C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-relinked-3140\\out\\b.png"]
  left: (0, 2)
 right: (1, 1)

---- tests::import_move::a_photo_removed_before_the_move_worker_keeps_its_original stdout ----

thread 'tests::import_move::a_photo_removed_before_the_move_worker_keeps_its_original' (1740) panicked at crates/engine/src/tests/import_move.rs:1365:5:
assertion `left == right` failed: ["the photo was undone, removed or relinked in the library: the original stays; the photo uses the copy at C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-removed-3140\\out\\a.png", "another photo in the library uses it now: the original stays; the photo uses the copy at C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-removed-3140\\out\\b.png"]
  left: (0, 2)
 right: (1, 1)

---- tests::import_move::a_poisoned_claim_still_lets_the_library_and_the_move_worker_through stdout ----

thread '<unnamed>' (3668) panicked at crates/engine/src/tests/import_move.rs:1408:9:
a thread panicked while it held the claim

thread 'tests::import_move::a_poisoned_claim_still_lets_the_library_and_the_move_worker_through' (5132) panicked at crates/engine/src/tests/import_move.rs:1415:5:
assertion `left == right` failed: [Kept { path: "C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-poisoned-3140\\card\\a.png", reason: "the photo was undone, removed or relinked in the library: the original stays; the photo uses the copy at C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-poisoned-3140\\out\\a.png" }, Kept { path: "C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-poisoned-3140\\card\\b.png", reason: "another photo in the library uses it now: the original stays; the photo uses the copy at C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-poisoned-3140\\out\\b.png" }]
  left: (0, 2)
 right: (1, 1)

---- tests::import_move::a_waiting_original_a_new_photo_refers_to_stays stdout ----

thread 'tests::import_move::a_waiting_original_a_new_photo_refers_to_stays' (7760) panicked at crates/engine/src/tests/import_move.rs:1567:5:
assertion `left == right` failed: ["another photo in the library uses it now: the original stays; the photo uses the copy at C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-new-reference-3140\\out\\a.png", "another photo in the library uses it now: the original stays; the photo uses the copy at C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-new-reference-3140\\out\\b.png"]
  left: (0, 2)
 right: (1, 1)

---- tests::import_move::files_that_change_after_the_comparison_keep_the_original stdout ----

thread 'tests::import_move::files_that_change_after_the_comparison_keep_the_original' (2484) panicked at crates/engine/src/tests/import_move.rs:1510:5:
assertion `left == right` failed: ["C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-recheck-source-3140\\out\\b.png is missing or changed: the original is kept"]
  left: (1, 1)
 right: (0, 2)

---- tests::import_move::only_changes_that_name_the_original_being_removed_are_refused stdout ----

thread 'tests::import_move::only_changes_that_name_the_original_being_removed_are_refused' (8740) panicked at crates/engine/src/tests/import_move.rs:1958:5:
assertion `left == right` failed: ["another photo in the library uses it now: the original stays; the photo uses the copy at C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\lc-move-at-unlink-3140\\out\\b.png"]
  left: (1, 1)
 right: (2, 0)


failures:
    tests::import_move::a_change_under_way_when_the_worker_reaches_its_original_is_waited_for
    tests::import_move::a_file_named_like_an_original_with_its_size_and_time_keeps_it
    tests::import_move::a_later_batch_that_restores_or_promotes_goes_in_and_keeps_no_original
    tests::import_move::a_move_run_in_place_keeps_an_original_whose_name_a_change_under_way_reserved
    tests::import_move::a_photo_relinked_before_the_move_worker_keeps_its_original
    tests::import_move::a_photo_removed_before_the_move_worker_keeps_its_original
    tests::import_move::a_poisoned_claim_still_lets_the_library_and_the_move_worker_through
    tests::import_move::a_waiting_original_a_new_photo_refers_to_stays
    tests::import_move::files_that_change_after_the_comparison_keep_the_original
    tests::import_move::only_changes_that_name_the_original_being_removed_are_refused

test result: FAILED. 1760 passed; 10 failed; 6 ignored; 0 measured; 2620 filtered out; finished in 115.53s

$ lightcraft-ui-egui/test/display_names 

running 3 tests
test guard_distinguishes_labels_from_identifiers_and_comments ... ok
test guard_scans_production_after_test_only_items ... ok
test production_display_names_stay_neutral ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s

$ lightcraft-ui-egui/test/flatpak_updates 

running 1 test
test flatpak_update_permissions ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ lightcraft-ui-egui/test/it --skip docking_workflows:: --skip export_dropdown_keys:: --skip photo_name:: --skip sidebar_branch:: --skip thumb_size_slider::

running 33 tests
test accessibility::a_slider_value_field_is_named_value_and_describes_how_to_use_it ... ok
test accessibility::import_button_describes_its_shortcut_as_this_platform_writes_it ... ok
test accessibility::canvas_handles_are_named_with_their_position ... ok
test accessibility::keyboard_can_replace_the_unavailable_denoiser_for_one_photo ... ok
test accessibility::screen_reader_increment_moves_a_slider ... ok
test accessibility::canvas_tool_sliders_are_reachable_with_tab ... ok
test accessibility::smart_rules_match_preview_is_live_after_keyboard_toggle ... ok
test accessibility::tool_strip_and_toolbar_buttons_are_named_by_label_with_the_shortcut_as_description ... ok
test accessibility::the_settings_filter_reads_the_tabs_without_touching_the_tree ... ok
test dialog_role::an_alert_carries_what_it_says_as_its_description ... ok
test dialog_role::a_library_that_could_not_be_opened_is_a_modal_alert_dialog ... ok
test dialog_role::settings_is_a_dialog_too ... ok
test dialog_role::the_quit_prompt_and_a_settings_notice_are_modal_alert_dialogs ... ok
test dialog_role::every_dialog_is_a_modal_dialog_with_its_title ... ok
test filmstrip_names::a_filmstrip_thumbnail_is_named_exactly_like_the_grid_cell_for_the_same_photo ... ok
test filmstrip_names::the_active_filmstrip_thumbnail_is_announced_as_selected ... ok
test grid_names::a_date_header_is_named_with_the_text_it_shows ... ok
test filmstrip_names::a_filmstrip_thumbnail_is_named_with_its_rating_flag_and_label ... ok
test landmarks::an_empty_filmstrip_is_still_a_landmark_and_says_why ... ok
test landmarks::the_grid_is_the_main_landmark_in_the_photo_grid ... ok
test local_places::a_built_in_place_offers_no_rename_or_move ... ok
test landmarks::the_bars_are_toolbars_and_the_panels_are_landmarks_in_detail ... ok
test local_places::a_kept_folder_renames_from_its_real_name ... ok
test sidebar_folders_import::an_empty_folders_names_its_two_import_rows ... ok
test sidebar_folders_import::the_local_hover_line_is_translated ... ok
test sidebar_folders_import::hovering_local_says_it_is_the_computers_own_folders ... ok
test sidebar_names::a_disclosure_triangle_names_its_row ... ok
test sidebar_names::a_month_triangle_names_its_year ... ok
test sidebar_names::a_keyword_list_triangle_names_its_keyword ... ok
test thumb_cells::a_filmstrip_thumbnail_is_a_selectable_cell ... ok
test thumb_cells::a_grid_cell_is_a_selectable_cell ... ok
test accessibility::every_interactive_node_has_a_name_in_every_view_and_tool ... ok
test accessibility::tab_walks_the_right_panels_top_to_bottom ... ok

test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 50 filtered out; finished in 26.09s

