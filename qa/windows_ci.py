"""Windows release gates, run from the root of the working tree (Python 3.11+)."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tomllib
import zipfile

EXE = "SmoothDesktopPersonal.exe"
MARKER = Path("release/version.txt")
STABLE = re.compile(r"v(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}")
TESTS = [
    "run_and_search_avoid_the_bar_on_every_edge",
    "keys_as_xterm_sends_them",
    "it_runs_there_and_then_rests",
    "a_blur_keeps_what_is_even_and_spreads_what_is_not",
    "the_list_has_round_corners_glass_and_a_shadow",
    "what_the_window_of_windows_says_is_understood",
    "ran::tests::",
    "folders::tests::",
    "native_window_waits_for_a_verified_unchanged_destination",
    "winrust_tools_reveal_in_the_selected_manager",
    "resident_selection_is_a_child_not_a_command",
    "resident_updates_are_coalesced",
    "wndproc::handoff::tests::",
    "a_tap_leaves_the_card_and_a_long_press_takes_it_along",
    "a_fade_can_turn_round",
    "the_card_stands_by_its_file",
    "what_was_asked_for_is_read_from_the_command_line",
    "store_fallback_respects_cancellation_and_paths",
    "filters_reach_the_windows_index",
    "everything_scopes_keep_queries_literal",
    "only_what_was_asked_for",
    "the_apps_stay_under_the_pointer",
    "a_strip_lies_along_its_edge_and_is_known_when_it_is_lost",
    "both_halves_keep_room",
    "a_dropped_tab_is_on_the_side_it_was_dropped",
    "playback_only_keeps_the_saved_order_and_shortcut_access",
    "a_moved_bar_does_not_redirect_volume_steps",
    "dragged_shortcut_names_stay_in_their_directory",
    "a_dragged_file_brings_one_window_forward_or_offers_all",
    "only_programs_pin_to_the_logo_or_start_panel",
    "start_links_exclude_web_and_folder_shortcuts",
    "typing_filters_a_substring_of_the_name_only",
    "pictures_and_videos_have_neighbours",
    "the_view_tells_its_folder_and_order",
    "music_is_told_what_to_do",
    "audio::tests::",
    "two_steps_go_together",
    "stale_levels_after_pause_are_ignored",
    "a_smaller_picture_is_the_mean_of_the_large_one_around_its_ink",
    "a_tap_leaves_the_card_and_a_long_press_takes_it_along",
    "the_shell_copies_a_file_beside_itself",
    "memory_that_goes_away_is_no_crash",
    "one_thread_of_ours_at_a_time",
    "a_battery_stands_out_when_something_is_up",
    "a_file_is_not_moved_to_where_it_is",
    "an_administrator_gets_the_folder_and_a_window_of_their_own",
    "the_first_row_in_view_is_found",
    "the_finished_picture_comes_back_only_for_what_it_was_made_of",
    "picker_shortcuts_follow_registry_and_protect_text_edits",
    "one_card_under_several_ids_stays_one_and_twins_stay_two",
    "poll_tells_pending_from_arrived_and_from_a_finished_worker",
    "delayed_win_e_preserves_logo_and_active_searches",
    "the_caret_goes_the_way_the_text_is_read",
    "keys::tests::",
    "win_d_toggles_once",
    "win_d_leaves_modified_shortcuts",
    "desks::show::tests::",
    "show_desktop_is_a_button_without_a_panel",
    "snip::tests::",
    "capture_rows_reverse_and_skip_padding",
    "caret_anchor_rejects_hidden_or_empty_lines",
    "chinese_calendar_preserves_agenda_and_links_the_notice",
    "holiday_updates",
    "china_calendar_starts_on_monday_unless_the_user_chooses",
    "clipboard_tracks_caret_avoids_the_bar_and_can_be_dragged",
    "capsule_shelf_fills_gaps",
    "tray_strip_shares_the_base",
    "tray_overflow_",
    "bar_panels_keep_each_button_in_place",
    "panel_reveal_",
    "notification_card_never_occupies_home",
    "toast_hover_extends_only_the_visible_card",
    "the_mark_of_start_turns_around_its_middle_after_a_picture_too",
    "a_card_in_a_corner_is_clear_of_the_bar",
    "bar_panels_keep_each_button_in_place_for_notification_cards",
    "views::note::tests::",
    "tray_only_takes_space_for_visible_pins",
    "floating_panels_leave_their_islands_in_place",
    "clock_click_keeps_home_and_calendar_on_the_status_island",
    "start_opens_where_it_is_told_to",
    "status_labels_share_a_visual_centre",
    "ink_center_keeps_non_digit_signs_aligned",
    "start_logo_",
    "what_is_said_of_one_screen_counts_beside_others",
    "a_pill_never_lies_on_what_is_open_beside_an_upright_bar",
    "menu_follows_an_island_when_a_panel_closes",
    "desktop_layout_equal_depth_and_per_display_lock",
    "a_full_bar_gives_up_widgets_before_apps",
    "the_recycle_bin_stays_when_the_apps_are_many",
    "win_tab_toggles_once_even_if_win_is_released_first",
    "overview_leaves_the_desktop_strip_below_every_preview",
    "desktop_controls_fit_and_keep_both_neighbours_in_reach",
    "edge_guard_finds_an_independent_start_surface",
    "taskbar::tests::edge_guard",
    "taskbar::tests::the_guard_can_recover",
    "taskbar::tests::no_ownership",
    "desktops_as_windows_writes_them_down",
    "shadows_keep",
    "views::find::tests::",
    "query_includes_active_ime_preedit",
    "the_current_desktop_comes_from_this_session",
    "icons_from_the_same_app_get_separate_pin_keys",
    "raising_after_explorer_refreshes_known_callbacks_without_using_up_missing_retries",
    "nobody_leaves_room_for_the_hidden_taskbar",
    "the_icon_of_one_window_ends_only_its_program",
    "a_pending_switch_does_not_follow_a_new_choice",
    "switcher_ignores_still_cursor_until_it_moves",
    "centered_start_resize_keeps_its_top_center_anchored",
    "the_bar_keeps_its_distance",
    "an_idle_hidden_pill_does_not_raise_a_space_warning",
    "app_titles_move_as_keyed_label_sprites",
    "a_floating_home_panel_lies_in_the_middle_of_the_screen",
    "quick_search_leaves",
    "a_lone_start_app",
    "every_setting_is_on_one_page",
    "everything_has_a_translation",
    "tools_obey_upstream_choices",
    "guard::tests::",
    "update::tests::",
    "an_automatic_restart_needs_two_uninterrupted_idle_minutes_and_no_activity",
]


def require(ok, msg):
    if not ok:
        raise SystemExit(msg)


def version():
    return tomllib.loads(Path("Cargo.toml").read_text("utf-8"))["workspace"]["package"]["version"]


def release_tag(event, ref, before, manual, subject=""):
    """Only explicit publish requests. Updating a source baseline never implies publishing."""
    if event == "workflow_dispatch" and manual:
        require(ref == "refs/heads/main", "Run manual releases from main.")
        return manual
    if event != "push":
        return ""
    if ref.startswith("refs/tags/v"):
        return ref.removeprefix("refs/tags/")
    if ref != "refs/heads/main" or not MARKER.is_file():
        return ""
    require(re.fullmatch("[0-9a-f]{40}", before), "Missing push base.")
    tag = MARKER.read_text("utf-8-sig").strip()
    if before != "0" * 40:
        # The whole push may span several commits. Do not treat a missing base as an initial upload.
        prior = subprocess.check_output(["git", "ls-tree", "--name-only", before, "--", MARKER.as_posix()])
        if prior:
            old = subprocess.check_output(["git", "show", f"{before}:{MARKER.as_posix()}"])
            if tag == old.decode("utf-8-sig").strip() and subject != f"release: retry {tag}":
                return ""
    require(tag, "Empty release marker.")
    return tag


def notes(tag):
    require(STABLE.fullmatch(tag) and tag == "v" + version(), "Expected a stable tag matching Cargo.toml.")
    changelog = Path("CHANGELOG.md").read_text("utf-8-sig")
    header = re.search(r"(?m)^#{1,2} (?:Smooth Desktop Personal )?v?" + re.escape(tag[1:]) + r"[ \t]*$", changelog)
    require(header, f"Missing changelog entry for {tag}.")
    text = re.split(r"(?m)^#{1,2} ", changelog[header.end():], maxsplit=1)[0].strip()
    require(text, "Release notes must be nonempty.")
    return text


def decide():
    e = os.environ
    tag = release_tag(e["GITHUB_EVENT_NAME"], e["GITHUB_REF"], e.get("BEFORE", ""), e.get("MANUAL", ""),
                      subprocess.check_output(["git", "log", "-1", "--format=%s"]).decode("utf-8", "replace").strip())
    if tag:
        notes(tag)
    with open(e["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
        print(f"tag={tag}", file=out)
    print(f"Release request {tag}" if tag else "CI only")


def check_windows():
    # Compile the combined feature set once. Test matching is verified to catch a renamed filter.
    args = ["cargo", "test", "--locked", "-p", "smooth-platform", "-p", "smooth-compose",
            "-p", "rust-explorer", "-p", "winrust-picker", "-p", "rtaskmgr-win32",
            "-p", "smooth-terminal", "-p", "smooth-shell", "--lib", "--bins", "--", "--color", "never", *TESTS]
    result = subprocess.run(args, stdout=subprocess.PIPE, encoding="utf-8", errors="replace")
    print(result.stdout, flush=True)
    result.check_returncode()
    passed = re.findall(r"(?m)^test (\S+) \.\.\. ok$", result.stdout)
    for needle in TESTS:
        require(any(needle in test for test in passed), f"Did not run expected test group {needle}.")


def notices():
    meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version=1",
                                               "--locked", "--filter-platform", "x86_64-pc-windows-msvc"]))
    lines = ["Cargo dependencies, including test and build tools", ""]
    licenses = {}
    for package in meta["packages"]:
        if not package["source"]:
            continue
        name = f"{package['name']} {package['version']}"
        lines.append(f"{name} | {package['license']} | {package['repository'] or package['source']}")
        for f in sorted(Path(package["manifest_path"]).parent.iterdir()):
            if not f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE")):
                continue
            for item in [f] if f.is_file() else sorted(f.rglob("*")):
                if item.is_file() and item.stat().st_size < 200000:
                    text = item.read_text("utf-8", errors="replace").strip()
                    licenses.setdefault(text, []).append(name)
    for text, names in licenses.items():
        lines.extend(["", ", ".join(names), text])
    return "\n".join(lines)


def imports(data):
    """Resolve normal PE32+ import descriptors. Ignore embedded text and delay-loaded names."""
    def unpack(fmt, pos):
        require(pos + struct.calcsize(fmt) <= len(data), "Truncated PE header or import.")
        return struct.unpack_from(fmt, data, pos)

    pe, = unpack("<I", 0x3C)
    require(data[:2] == b"MZ" and data[pe:pe+6] == b"PE\0\0\x64\x86", "Need Windows x64.")
    count, = unpack("<H", pe + 6)
    size, = unpack("<H", pe + 20)
    opt = pe + 24
    require(size >= 128 and unpack("<H", opt)[0] == 0x20B and unpack("<I", opt + 108)[0] >= 2,
            "Missing PE32+ data directories.")
    first, length = unpack("<II", opt + 120)
    require(first and 40 <= length <= len(data), "Missing or invalid import directory.")
    sections = [unpack("<III", opt + size + n * 40 + 12) for n in range(count)]

    def offset(rva, n):
        for base, raw_size, start in sections:
            delta = rva - base
            if 0 <= delta <= raw_size - n and start + delta + n <= len(data):
                return start + delta, min(start + raw_size, len(data))
        raise SystemExit("Import RVA outside the file.")

    names = set()
    for index in range(0, length - 19, 20):
        pos, _ = offset(first + index, 20)
        descriptor = unpack("<IIIII", pos)
        if not any(descriptor):
            require(names, "Empty import table.")
            return names
        pos, limit = offset(descriptor[3], 1)
        end = data.find(b"\0", pos, limit)
        require(end > pos, "Invalid imported DLL name.")
        names.add(data[pos:end].decode("ascii").lower())
    raise SystemExit("Unterminated import table.")


def check_standalone(data):
    require(len(data) <= 64 << 20, "Update asset exceeds the client download limit.")
    forbidden = {"vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll", "webview2loader.dll"}
    bad = imports(data) & forbidden
    require(not bad, f"The MSVC update requires external DLLs: {sorted(bad)}")


def package():
    out = Path("out")
    out.mkdir(exist_ok=True)
    exe = out / EXE
    shutil.copyfile("target/release/smooth-desktop.exe", exe)
    data = exe.read_bytes()
    check_standalone(data)
    v = version()
    result = subprocess.run([str(exe.resolve()), "--version"], capture_output=True, check=True,
                            creationflags=subprocess.CREATE_NO_WINDOW, timeout=30)
    require(result.stdout.strip() == f"Smooth Desktop Personal {v}".encode(), f"Wrong version: {result}")
    print(result.stdout.decode().strip())
    if __name__ == "__main__" and sys.platform == "win32" and os.getenv("GITHUB_ACTIONS") == "true":
        from smoke_folders import verify_selection
        verify_selection(exe.resolve())
    if not os.getenv("TAG"):
        return
    (out / "notes.md").write_text(notes(os.environ["TAG"]) + "\n", encoding="utf-8")
    archive = out / f"SmoothDesktopPersonal-{v}-win64.zip"
    base = "SmoothDesktopPersonal/"
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        z.write(exe, base + EXE)
        for path in ["README.md", "CHANGELOG.md", "LICENSE", "Restore-Windows.cmd",
                     "qa/TaskbarCheck.ps1", "licenses/winrust/LICENSE-APACHE", "licenses/winrust/LICENSE-MIT"]:
            z.write(path, base + path)
        z.writestr(base + "licenses/THIRD-PARTY.txt", notices())
    with zipfile.ZipFile(archive) as z:
        require(z.testzip() is None and z.read(base + EXE) == data, "Bad portable archive.")
    checksums = "".join(f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n" for p in [exe, archive])
    (out / "SHA256SUMS.txt").write_bytes(checksums.encode("ascii"))
    print(checksums)


if __name__ == "__main__":
    {"decide": decide, "test": check_windows, "package": package}[sys.argv[1]]()
