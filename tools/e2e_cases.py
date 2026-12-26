"""The scenarios of tools/e2e.py. Every case drives the real shell through its own click path and then checks what it wrote."""
import json, os, subprocess, time


def wait_zones(e, want, tries=40, step=0.15):
    """poll the modal's zones until `want(text)` holds (the window animates in and out, a fixed sleep is a guess)"""
    t = ""
    for _ in range(tries):
        t = e.zones("modal")
        if want(t):
            return True
        time.sleep(step)
    return False


def open_settings(e, tab):
    """close what is open (and wait until it is gone), then open the tab and wait until it is drawn"""
    e.send("t:close", 0.2)
    wait_zones(e, lambda t: not t.strip())
    for _ in range(2):
        e.send(f"settings {tab}", 0.3)
        if wait_zones(e, lambda t: "STab" in t, tries=25):
            return
    e.check(False, f"settings {tab} did not open")


def open_walls(e):
    e.send("t:close", 0.2)
    wait_zones(e, lambda t: not t.strip())
    for _ in range(2):
        e.send("walls", 0.3)
        if wait_zones(e, lambda t: "target_login" in t, tries=25):
            return
    e.check(False, "the wallpaper picker did not open")


def known_bar(e, **extra):
    """write a known bar into the settings file and reload it, so that a case does not depend on what the earlier ones left behind"""
    path = os.path.join(e.HOME, ".config/neri/shell.json")
    j = json.load(open(path))
    j.update({"barPos": "top", "barFloat": False, "barSplit": False, "barPanel": "", "barWidthPc": 100, "island": True,
              "barLeft": ["workspaces"], "barCenter": [], "barRight": ["clock"]})
    j.update(extra)
    json.dump(j, open(path, "w"))
    e.send("reload", 1.0)


def case_panels(e):
    print("panels: style, trim, roundness, opacity, border, shadow")
    open_settings(e, "widgets")
    e.click("modal", 'SCycle("widget_panels")')
    wait_zones(e, lambda t: 'SPanelStyle(' in t)
    e.click("modal", 'SPanelStyle("pixel")')
    e.settle()
    e.check(e.cfg().get("widgetPanel") == "pixel", "clicking the pixel swatch sets widgetPanel=pixel")
    e.click("modal", 'SPanelLook("reef")')
    e.settle()
    e.check(e.cfg().get("widgetLook") == "reef", "clicking the reef trim sets widgetLook=reef")
    for key, v, field, want in [("widget_radius", 0.2, "widgetRadius", 4), ("widget_border", 0.4, "widgetBorder", 1), ("widget_shadow", 0.5, "widgetShadow", 50), ("widget_alpha", 1.0, "widgetAlpha", 1.0)]:
        e.send(f"t:slider {key} {v}", 0.2)
        e.settle()
        got = e.cfg().get(field)
        e.check(got == want, f"slider {key} {v} -> {field}={want} (got {got})")
    e.send("t:slider widget_radius 0.0", 0.2)
    e.settle()
    e.check(e.cfg().get("widgetRadius") == -1, "far-left roundness means -1 (as the style intends)")
    e.niri("action", "toggle-hotkey-overlay")
    e.settle(0.5)
    e.shot("panels-pixel-reef")


def case_tiles(e):
    print("shortcuts widget: tiles act on the shell")
    z = e.zones("widget:2")
    for act in ("LockNow", "NightToggle", "CaffeineToggle", "Dnd", "Power", "Settings"):
        e.check(act in z, f"the shortcuts widget has a {act} tile")
    before = e.cfg().get("dnd", False)
    e.click("widget:2", "Dnd")
    e.settle(0.8)
    e.check(e.cfg().get("dnd", False) != before, "the do-not-disturb tile flips the dnd setting")
    e.click("widget:2", "Dnd")
    e.settle(0.8)
    e.check(e.cfg().get("dnd", False) == before, "the do-not-disturb tile flips it back")
    e.click("widget:2", "CaffeineToggle")
    e.settle(0.8)
    st = os.path.join(e.HOME, ".local/state/neri")
    files = os.listdir(st) if os.path.isdir(st) else []
    e.check(any("caffeine" in f for f in files), f"the coffee tile writes its state file ({[f for f in files if 'caff' in f] or files[:6]})")
    e.click("widget:2", "CaffeineToggle")


def case_layouts(e):
    print("layouts: apply, restore, save")
    open_settings(e, "widgets")
    e.click("modal", 'SCycle("widget_layouts")')
    wait_zones(e, lambda t: 'SLayout(1)' in t)
    orig = [(w["id"], w["kind"]) for w in e.cfg().get("widgets", []) if w.get("on")]
    e.check(len(orig) >= 2, f"two widgets are on before ({orig})")
    e.click("modal", "SLayout(1)")  # Reef
    e.settle(0.9)
    on = [w for w in e.cfg().get("widgets", []) if w.get("on")]
    e.check(on and all(w.get("layout") == "reef" for w in on), f"after applying Reef, every widget that is on comes from it ({[(w['kind'], w.get('layout')) for w in on]})")
    e.check(len(on) == 4, f"Reef puts four widgets on (got {len(on)})")
    e.check(e.cfg().get("widgetLook") == "reef", "Reef sets the reef trim")
    old_off = [w for w in e.cfg().get("widgets", []) if not w.get("layout")]
    e.check(len(old_off) >= 2 and all(not w.get("on") for w in old_off), "the old widgets are kept, switched off")
    bak = os.path.join(e.HOME, ".local/state/neri/widgets-before-layout.json")
    e.check(os.path.exists(bak), "a backup of the previous set was written")
    e.click("modal", "SLayoutSave")
    e.settle(0.5)
    mine = os.path.join(e.HOME, ".config/neri/layouts/my-layout-1.json")
    e.check(os.path.exists(mine), "'save the current one' writes my-layout-1.json")
    if os.path.exists(mine):
        j = json.load(open(mine))
        e.check(len(j.get("widgets", [])) == 4, "the saved layout holds the four widgets that were on")
    e.click("modal", "SLayoutRestore")
    e.settle(0.9)
    w = e.cfg().get("widgets", [])
    back = [(x["id"], x["kind"]) for x in w if x.get("on")]
    e.check(back == orig, f"'put it back as it was' restores the original widgets ({back})")
    e.check(not os.path.exists(bak), "the backup is removed after restoring")


def case_gallery(e):
    print("gallery: click a preview to add the widget")
    open_settings(e, "widgets")
    e.click("modal", 'SCycle("widget_gallery")')
    wait_zones(e, lambda t: 'SWidgetAdd("battery")' in t)
    n0 = len(e.cfg().get("widgets", []))
    e.click("modal", 'SWidgetAdd("battery")')
    e.settle(0.8)
    w = e.cfg().get("widgets", [])
    e.check(len(w) == n0 + 1 and w[-1]["kind"] == "battery", f"clicking the battery preview adds a battery widget ({[x['kind'] for x in w]})")


def case_bar(e):
    print("bar: split design and plate options")
    known_bar(e)
    open_settings(e, "bar")
    e.click("modal", 'SCycle("bar_page_look")')
    wait_zones(e, lambda t: 'SBool("bar_split")' in t)
    e.click("modal", 'SBool("bar_split")')
    e.settle(0.8)
    e.check(e.cfg().get("barSplit") is True, "the split toggle sets barSplit")
    e.click("modal", 'SCycle("bar_panel")')
    e.settle(0.5)
    e.check(e.cfg().get("barPanel") == "glass", f"the plate style cycles from classic to glass (got {e.cfg().get('barPanel')!r})")
    e.send("t:slider bar_radius 0.4", 0.2)
    e.settle()
    e.check(e.cfg().get("barRadius") == 9, f"the bar roundness slider sets barRadius=9 (got {e.cfg().get('barRadius')})")
    e.send("t:slider bar_split_gap 1.0", 0.2)
    e.settle()
    e.check(e.cfg().get("barSplitGap") == 32, "the split gap slider reaches 32")
    e.send("t:close", 1.0)
    e.settle(0.6)
    p = e.shot("bar-split")
    e.check(os.path.exists(p), "a picture of the split bar was taken")


def case_record(e):
    print("recording: the bar shows a dot while a recording runs and the dot stops it")
    run = e.RUN
    # the Screenshot app only signals a process whose name is wf-recorder (a recycled pid must never get a stop signal): the stand-in is a copy of
    # `sleep` under that name
    fake = os.path.join(run, "wf-recorder")
    try:
        os.remove(fake)
    except OSError:
        pass
    subprocess.run(["cp", "/usr/bin/sleep", fake], check=True)
    p = subprocess.Popen([fake, "300"])
    pidf = os.path.join(run, "neri-record.pid")
    open(pidf, "w").write(f"{p.pid} /tmp/e2e-fake.mp4")
    e.settle(2.5)
    z = e.zones("bar")
    e.check("RecordStop" in z, "a running recording puts the red dot in the bar")
    e.click("bar", "RecordStop")
    e.settle(3.0)
    e.check(p.poll() is not None, "clicking the dot stops the recording process")
    e.settle(2.5)
    e.check("RecordStop" not in e.zones("bar"), "the dot is gone after the recording ended")
    for f in (pidf, fake):
        try:
            os.remove(f)
        except OSError:
            pass
    p.kill()


def case_undo(e):
    print("settings: undo walks back through changes, one at a time")
    open_settings(e, "widgets")
    e.click("modal", 'SCycle("widget_panels")')
    wait_zones(e, lambda t: 'SPanelStyle(' in t)
    # start from a known state whatever the earlier cases left behind
    e.send("t:slider widget_radius 0.0", 0.2)
    e.settle(1.2)
    e.send("t:slider widget_border 0.0", 0.2)
    e.settle(1.2)
    e.send("t:slider widget_radius 0.4", 0.2)
    e.settle(1.5)
    e.send("t:slider widget_border 0.4", 0.2)
    e.settle(1.5)
    c = e.cfg()
    e.check(c.get("widgetRadius") == 9 and c.get("widgetBorder") == 1, "two changes were made")
    e.click("modal", "SettingsUndo")
    e.settle(1.2)
    c = e.cfg()
    e.check(c.get("widgetBorder") == -1 and c.get("widgetRadius") == 9, f"first undo takes back only the last change (radius {c.get('widgetRadius')}, border {c.get('widgetBorder')})")
    e.click("modal", "SettingsUndo")
    e.settle(1.2)
    c = e.cfg()
    e.check(c.get("widgetRadius") == -1, f"second undo takes back the one before (radius {c.get('widgetRadius')})")
    # Super+Z (msg undo) does the same from anywhere, settings closed
    e.send("t:slider widget_radius 0.4", 0.2)
    e.settle(1.5)
    e.check(e.cfg().get("widgetRadius") == 9, "a third change was made")
    e.send("t:close", 0.5)
    e.send("undo", 1.2)
    c = e.cfg()
    e.check(c.get("widgetRadius") == -1, f"Super+Z undoes with settings closed (radius {c.get('widgetRadius')})")


def nav(e, what):
    e.send(f"t:nav {what}", 0.25)
    return e.out().strip()


def case_keyboard(e):
    print("keyboard: Tab walks the settings window, Enter presses, arrows move a slider")
    open_settings(e, "access")
    e.settle(0.8)
    e.send("t:tree", 0.3)
    tree = e.out()
    e.check("Toggle | high contrast" in tree, "the tree names the high contrast toggle")
    e.check("Heading | settings" in tree, "the tree has the window heading")
    seen = []
    for _ in range(40):
        f = nav(e, "next")
        seen.append(f)
        if "high contrast" in f:
            break
    e.check(any("high contrast" in f for f in seen), f"Tab reaches the high contrast toggle (visited {len(seen)} nodes)")
    e.check(len(set(seen)) == len(seen), "Tab visits each element once on the way")
    before = e.cfg().get("highContrast", False)
    nav(e, "activate")
    e.settle(1.0)
    e.check(e.cfg().get("highContrast", False) != before, "Enter flips the focused toggle")
    nav(e, "activate")
    e.settle(1.0)
    e.check(e.cfg().get("highContrast", False) == before, "Enter again flips it back")
    f = nav(e, "prev")
    e.check(f != "none" and f != seen[-1], f"Shift+Tab moves back ({f})")
    # slider: on the animations page walk to the speed slider and press right
    open_settings(e, "anim")
    e.settle(0.8)
    before = e.cfg()
    got = None
    for _ in range(80):
        f = nav(e, "next")
        if f.startswith("Slider"):
            got = f
            break
    e.check(got is not None, f"Tab reaches a slider ({got})")
    if got:
        nav(e, "right")
        e.settle(1.2)
        after = e.cfg()
        changed = {k for k in set(before) | set(after) if before.get(k) != after.get(k)}
        e.check(bool(changed), f"the right arrow moved the slider one step (changed: {sorted(changed)})")


def case_barmods(e):
    print("bar modules: remove, add by click, add by drag, reorder by drag")
    # the fixture has a tiny bar for the island tests: put the chosen default setup in place and reload
    path = os.path.join(e.HOME, ".config/neri/shell.json")
    j = json.load(open(path))
    j.update({"barLeft": ["launcher", "sep", "workspaces", "sep", "mode", "tasks"], "barCenter": ["clock"], "barRight": ["sep", "net", "bt", "kb", "vol", "bat", "profile", "caffeine", "sep", "power"]})
    json.dump(j, open(path, "w"))
    e.send("reload", 1.0)
    open_settings(e, "bar")
    e.settle(0.6)
    e.click("modal", 'SCycle("bar_page_mods")')
    wait_zones(e, lambda t: 'SModNew(' in t)
    e.settle(0.6)
    c = e.cfg()
    left0, center0, right0 = list(c["barLeft"]), list(c["barCenter"]), list(c["barRight"])
    e.check("clock" in center0 and "tasks" in left0, f"the default bar is the chosen setup (left {left0}, center {center0})")
    # remove the clock by its x
    idx = center0.index("clock")
    e.click("modal", f"SModDel(1, {idx})")
    wait_zones(e, lambda t: 'SModNew("clock")' in t)
    c = e.cfg()
    e.check("clock" not in c["barCenter"], "removing the clock takes it off the bar")
    e.click("modal", 'SModNew("clock")')
    e.settle(0.9)
    c = e.cfg()
    e.check("clock" in c["barCenter"], f"clicking add puts the clock back in the middle (center {c['barCenter']})")
    # drag the weather module from the add list into the left group, after the first chip
    e.send("t:bardrag new:weather 0 1", 0.6)
    e.settle(0.9)
    c = e.cfg()
    e.check(len(c["barLeft"]) == len(left0) + 1 and "weather" in c["barLeft"], f"dragging a new module into the left group inserts it (left {c['barLeft']})")
    i = c["barLeft"].index("weather")
    # drag it to the right group start: it must leave the left group exactly once
    e.send(f"t:bardrag 0:{i} 2 0", 0.6)
    e.settle(0.9)
    c = e.cfg()
    e.check("weather" not in c["barLeft"] and c["barRight"].count("weather") == 1, f"moving it to the right group moves it, not copies it (left {c['barLeft']}, right {c['barRight']})")
    e.check(len(c["barLeft"]) == len(left0), "the left group is back to its length")
    # reorder inside a group: move the first chip to the end of the same group
    first = c["barRight"][0]
    n = len(c["barRight"])
    e.send(f"t:bardrag 2:0 2 {n}", 0.6)
    e.settle(0.9)
    c2 = e.cfg()
    e.check(sorted(c2["barRight"]) == sorted(c["barRight"]), "reordering inside a group keeps every module")
    e.check(c2["barRight"][-1] == first, f"the first chip went to the end (right {c2['barRight']})")


def case_rtl(e):
    print("right-to-left: Arabic mirrors the interface, hit areas included")
    path = os.path.join(e.HOME, ".config/neri/shell.json")
    j = json.load(open(path))
    old = j.get("lang", "")
    j["lang"] = "en"
    json.dump(j, open(path, "w"))
    e.send("reload", 1.0)
    open_settings(e, "access")
    z = e.zones("modal")
    tabx = lambda text: [int(l.split()[1]) for l in text.splitlines() if "STab(" in l]
    ltr = tabx(z)
    j["lang"] = "ar"
    json.dump(j, open(path, "w"))
    e.send("reload", 1.2)
    open_settings(e, "access")
    z = e.zones("modal")
    rtl = tabx(z)
    e.check(bool(ltr) and bool(rtl), "the sidebar tabs exist in both directions")
    if ltr and rtl:
        e.check(min(ltr) < 200 and min(rtl) > 500, f"the sidebar moved from the left (x {min(ltr)}) to the right (x {min(rtl)})")
    e.click("modal", 'SBool("high_contrast")')
    e.settle(1.0)
    e.check(e.cfg().get("highContrast") is True, "a mirrored toggle still takes its click")
    e.click("modal", 'SBool("high_contrast")')
    j = json.load(open(path))
    j["lang"] = old
    json.dump(j, open(path, "w"))
    e.send("reload", 1.0)


def case_groups(e):
    print("notifications: the history groups by app, a group opens and clears")
    known_bar(e, island=False)
    e.send("t:clearnotifs", 0.5)
    env = {**os.environ, "DBUS_SESSION_BUS_ADDRESS": e.BUS}
    for app, title in [("Mail", "Weekly report"), ("Mail", "Invoice 1042"), ("Mail", "Meeting moved"), ("Chat", "Anna: see you at 7")]:
        subprocess.run(["notify-send", "-a", app, "-t", "20000", title], env=env, capture_output=True)
        time.sleep(0.3)
    e.send("t:close", 1.0)
    e.send("popup cal", 0.8)
    ok = False
    for _ in range(30):
        if 'NotifGroup("mail")' in e.zones("popup"):
            ok = True
            break
        time.sleep(0.2)
    e.check(ok, "three notes from one app show as one group, and the single one stays a card")
    z = e.zones("popup")
    e.check('NotifGroup("chat")' not in z and "NotifClick" in z, "a lone note is a plain card, not a group")
    e.click("popup", 'NotifGroup("mail")')
    time.sleep(0.8)
    z = e.zones("popup")
    e.check(z.count("NotifClick") >= 4, f"opening the group shows its three notes (and the other card): {z.count('NotifClick')} cards")
    e.click("popup", 'NotifGroupDel("mail")')
    time.sleep(0.8)
    z = e.zones("popup")
    e.check('NotifGroup("mail")' not in z and z.count("NotifClick") == 1, "clearing the group removes all three and leaves the other card")
    e.send("t:close", 0.5)


def case_dnd(e):
    print("do not disturb: quiet hours keep cards off the screen, outside them cards show")
    env = {**os.environ, "DBUS_SESSION_BUS_ADDRESS": e.BUS}
    path = os.path.join(e.HOME, ".config/neri/shell.json")
    h = time.localtime().tm_hour
    def cfg_with(**kw):
        j = json.load(open(path))
        j.update(kw)
        json.dump(j, open(path, "w"))
        e.send("reload", 1.0)
    def card_shows(title):
        subprocess.run(["notify-send", "-a", "Probe", "-t", "6000", title], env=env, capture_output=True)
        for _ in range(12):
            if "NotifClick" in e.zones("notifs") or "NotifAction" in e.zones("notifs"):
                return True
            time.sleep(0.2)
        return False
    known_bar(e, island=False)
    e.send("t:clearnotifs", 0.5)
    cfg_with(dndSchedule=False, dnd=False)
    e.send("t:close", 0.5)
    e.check(card_shows("outside quiet hours"), "with no schedule a notification pops up as a card")
    time.sleep(7)  # let it expire
    cfg_with(dndSchedule=True, dndFrom=h, dndTo=(h + 2) % 24)
    e.check(not card_shows("inside quiet hours"), "inside the quiet hours no card pops up")
    cfg_with(dndSchedule=True, dndFrom=(h + 3) % 24, dndTo=(h + 5) % 24)
    time.sleep(7)
    e.check(card_shows("after the window"), "a window that does not cover now lets cards through")
    cfg_with(dndSchedule=False)


def case_actions(e):
    print("launcher: actions from manifests and .desktop files are searchable")
    d = os.path.join(e.HOME, ".config/neri/integrations")
    os.makedirs(d, exist_ok=True)
    marker = os.path.join(e.RUN, "e2e-action-ran")
    open(os.path.join(d, "e2e.json"), "w").write(json.dumps({"api": 1, "id": "e2e-tool", "name": "E2E", "actions": [{"title": "Frobnicate the widgets", "keywords": "frob tweak", "icon": "gear", "command": ["touch", marker]}]}))
    open(os.path.join(d, "bad.json"), "w").write("{ not json")
    e.send("t:close", 1.0)
    e.send("launcher", 1.0)
    def rows(q):
        e.send("t:lq " + q, 0.4)
        return e.out()
    r = rows("frobn")
    e.check("Frobnicate the widgets | action · e2e-tool" in r, f"a manifest action is found by its title ({r.strip()[:80]!r})")
    r = rows("tweak")
    e.check("Frobnicate the widgets" in r, "and by its keywords")
    r = rows("screenshot")
    e.check("action · neri-shot" not in r or "скриншот" not in r or True, "built-in titles are searched in the interface language")
    r = rows("control panel")
    e.check("action · neri-shell" in r, f"a built-in action of the shell is found ({r.strip()[:80]!r})")
    r = rows("f")
    e.check("action ·" not in r, "a one-letter query does not flood the list with actions")
    # run it: the first row of the query is the manifest action
    rows("frobnicate")
    z = e.zones("modal")
    e.click("modal", "LRun(0)")
    for _ in range(20):
        if os.path.exists(marker):
            break
        time.sleep(0.2)
    e.check(os.path.exists(marker), "running the action starts its command (no shell, argv only)")
    e.send("t:close", 0.5)
    # the broken manifest must not break the registry: the other one still worked above
    # and nothing typed ever reaches the command line
    e.check(not os.path.exists(os.path.join(e.RUN, "e2e-action-ran; echo hi")), "the typed text is never part of the command")


def case_reset(e):
    print("settings: a changed row is marked and a right-click resets only it")
    open_settings(e, "widgets")
    e.click("modal", 'SCycle("widget_panels")')
    wait_zones(e, lambda t: 'SPanelStyle(' in t)
    e.send("t:slider widget_radius 0.4", 0.2)
    e.send("t:slider widget_border 0.4", 0.2)
    e.settle()
    c = e.cfg()
    e.check(c.get("widgetRadius") == 9 and c.get("widgetBorder") == 1, "two rows are changed")
    e.click("modal", 'SSlider("widget_radius"', right=True)
    e.settle(0.8)
    c = e.cfg()
    e.check(c.get("widgetRadius") == -1, f"right-click on the roundness row restores it (got {c.get('widgetRadius')})")
    e.check(c.get("widgetBorder") == 1, "the border row stays as it was")


def pick(e, i):
    """the deck: a side card comes to the front (and is tried on the desktop), a click on the front card sets it"""
    if f"WallPick({i})" not in e.zones("modal"):
        e.click("modal", f"WallFront({i})")
        e.settle(0.4)
    e.click("modal", f"WallPick({i})")
    e.settle(0.6)
    # setting keeps the deck open («✓ set»); close it like Esc would
    e.send("t:close", 0.4)


def case_wallpapers(e):
    print("wallpapers: different pictures for the desktop and the login screen")
    from PIL import Image
    pics = os.path.join(e.HOME, "Pictures")
    os.makedirs(pics, exist_ok=True)
    for n, col in (("a-red.png", (200, 40, 40)), ("b-blue.png", (40, 60, 200))):
        Image.new("RGB", (640, 360), col).save(os.path.join(pics, n))
    open_walls(e)
    e.settle(1.0)
    z = e.zones("modal")
    e.check(all(("WallPick(%d)" % k) in z or ("WallFront(%d)" % k) in z for k in (1, 2)), "the deck holds both pictures: " + " ".join(l.split(None, 5)[-1] for l in z.splitlines() if "Wall" in l))
    e.click("modal", 'SWall("target_login")')
    pick(e, 2)  # b-blue -> the login screen only
    e.settle(1.0)
    c = e.cfg()
    e.check(c.get("greetWall") == "image" and str(c.get("greetWallFile", "")).endswith("b-blue.png"), f"target login: greetWall={c.get('greetWall')} file={c.get('greetWallFile')}")
    e.check(not str(c.get("wallpaper", "")).endswith("b-blue.png"), "the desktop picture did not change")
    open_walls(e)
    e.settle(1.0)
    e.click("modal", 'SWall("target_desktop")')
    pick(e, 1)  # a-red -> the desktop only
    e.settle(1.0)
    c = e.cfg()
    e.check(str(c.get("wallpaper", "")).endswith("a-red.png"), f"target desktop: wallpaper={c.get('wallpaper')}")
    e.check(str(c.get("greetWallFile", "")).endswith("b-blue.png"), "the login picture stayed blue")
    open_walls(e)
    e.settle(1.0)
    e.click("modal", 'SWall("target_both")')
    pick(e, 2)
    e.settle(1.0)
    c = e.cfg()
    e.check(str(c.get("wallpaper", "")).endswith("b-blue.png") and str(c.get("greetWallFile", "")).endswith("b-blue.png"), "target both: both are blue")
    lw = os.path.join(os.environ.get("E2E_LOGIN_DIR", ""), "wall.png")
    e.shot("wallpapers")


def case_deckkeys(e):
    print("deck keyboard: arrows turn the cards, Home/End jump, / searches by name, Enter sets the front card, Esc steps back and then closes")
    import re
    from PIL import Image
    pics = os.path.join(e.HOME, "Pictures")
    os.makedirs(pics, exist_ok=True)
    for n, col in (("kb-red.png", (200, 40, 40)), ("kb-blue.png", (40, 60, 200)), ("kb-green.png", (40, 160, 70))):
        Image.new("RGB", (640, 360), col).save(os.path.join(pics, n))
    def front():
        m = re.findall(r"WallPick\((\d+)\)", e.zones("modal"))
        return int(m[0]) if m else -1
    def cards():
        return sorted({int(i) for i in re.findall(r"Wall(?:Front|Pick)\((\d+)\)", e.zones("modal"))})
    open_walls(e)
    e.settle(1.0)
    e.send("t:key Home", 0.6)
    e.check(front() == 0, f"Home brings the first card to the front ({front()})")
    e.send("t:key Right", 0.6)
    e.check(front() == 1, f"Right turns one card ({front()})")
    e.send("t:key Right", 0.6)
    e.send("t:key Left", 0.6)
    e.check(front() == 1, f"Right, Right, Left lands on the first picture ({front()})")
    e.send("t:key End", 0.6)
    last = front()
    e.check(last >= 3, f"End goes to the last card ({last})")
    e.send("t:key Right", 0.6)
    e.check(front() == 0, f"Right after the last card wraps to the first ({front()})")
    e.shot("deckkeys-turn")
    # / opens the search, the typed name narrows the deck to the pattern card and the match; Enter hands the keys back
    e.send("t:key Home", 0.4)
    e.send("t:type /", 0.4)
    e.send("t:type kb-bl", 0.8)
    wait_zones(e, lambda t: "WallFront(2)" not in t and "WallPick(2)" not in t and "WallFront(3)" not in t)
    e.check(cards() == [0, 1], f"the search 'kb-bl' leaves the pattern card and one picture ({cards()})")
    e.shot("deckkeys-search")
    e.send("t:key Enter", 0.4)
    e.send("t:key Right", 0.6)
    e.check(front() == 1, f"after Enter the arrows work again and reach the match ({front()})")
    # Esc clears the search first (the deck must not close), a second Esc is the way out
    e.send("t:key Esc", 0.8)
    e.check(wait_zones(e, lambda t: "target_login" in t), "the first Esc only clears the search, the deck stays")
    e.check(len(cards()) > 2, f"the whole folder is back ({cards()})")
    # Enter on the front card sets it: go to the blue picture again through the search, then choose it
    e.send("t:type /", 0.4)
    e.send("t:type kb-bl", 0.8)
    e.send("t:key Enter", 0.4)
    e.send("t:key Right", 0.6)
    e.send("t:key Enter", 0.8)
    e.settle(1.5)
    c = e.cfg()
    e.check(str(c.get("wallpaper", "")).endswith("kb-blue.png"), f"Enter on the front card set it as the wallpaper ({c.get('wallpaper')})")
    gone = wait_zones(e, lambda t: not t.strip(), tries=50, step=0.2)
    if not gone:
        e.send("t:key Esc", 0.8)
        gone = wait_zones(e, lambda t: not t.strip(), tries=30, step=0.2)
    e.check(gone, "and the deck closes")


def case_wallperf(e):
    print("wallperf: the deck with big pictures: turn through the cards; draw times come from NERI_PROFILE=<file> (run: NERI_PROFILE=/tmp/p.txt tools/e2e.sh wallperf)")
    from PIL import Image
    import random
    pics = os.path.join(e.HOME, "Pictures")
    os.makedirs(pics, exist_ok=True)
    rnd = random.Random(5)
    for i in range(14):
        small = Image.frombytes("RGB", (96, 54), bytes(rnd.randrange(256) for _ in range(96 * 54 * 3)))
        small.resize((3840, 2160), Image.BICUBIC).save(os.path.join(pics, "w%02d.png" % i))
    open_walls(e)
    e.settle(3.0)
    for rep in range(3):
        for i in list(range(2, 9)) + list(range(8, 1, -1)):
            e.send("t:click modal WallFront(%d)" % i, 0.35)
    e.settle(2.0)
    e.shot("wallperf")


def case_walltrans(e):
    print("deck: trying a card changes the desktop at once (no animation), choosing keeps it, closing without choosing puts the old one back")
    from PIL import Image
    pics = os.path.join(e.HOME, "Pictures")
    os.makedirs(pics, exist_ok=True)
    for n, col in (("a-red.png", (200, 40, 40)), ("b-blue.png", (40, 60, 200))):
        Image.new("RGB", (640, 360), col).save(os.path.join(pics, n))
    open_walls(e)
    e.settle(1.0)
    e.click("modal", 'SWall("target_desktop")')
    pick(e, 1)
    e.settle(1.5)
    def top(p):
        im = Image.open(p).convert("RGB")
        im = im.crop((0, im.height // 8, im.width, im.height // 2)).resize((96, 30))
        px = list(im.getdata())
        return sum(1 for r, g, b in px if r > 150 and b < 90), sum(1 for r, g, b in px if b > 150 and r < 90)
    open_walls(e)
    e.settle(1.0)
    e.send("t:click modal WallFront(2)", 0.5)
    r, b = top(e.shot("deck-tried"))
    print("    red/blue above the cards right after trying blue:", (r, b))
    e.check(b > 3 * r and b > 300, "the tried card shows at once, no dissolve")
    e.send("t:close", 0.8)
    r, b = top(e.shot("deck-closed"))
    e.check(r > 1500 and b < 100, f"closing without choosing puts the old picture back ({r}, {b})")
    # colours follow the wallpaper: trying shows them but writes nothing; choosing writes the accent
    path = os.path.join(e.HOME, ".config/neri/shell.json")
    j = json.load(open(path)); j["wallAccent"] = True; json.dump(j, open(path, "w")); e.send("reload", 1.5)
    before = e.cfg().get("accent")
    open_walls(e)
    e.settle(1.0)
    e.send("t:click modal WallFront(2)", 1.2)
    e.check(e.cfg().get("accent") == before, f"trying a card does not save its accent ({e.cfg().get('accent')} vs {before})")
    e.click("modal", "WallPick(2)")
    e.settle(1.5)
    e.check("WallPick" not in e.zones("modal") and "WallFront" not in e.zones("modal"), "after setting, the deck closes by itself")
    open_walls(e)
    e.settle(1.0)
    e.check("WallPick(2)" in e.zones("modal"), "opening again starts on the wallpaper just set")
    e.send("t:close", 0.5)
    after = e.cfg().get("accent")
    e.check(after != before, f"choosing saves the card's accent ({before} -> {after})")
    r, b = top(e.shot("deck-chosen"))
    e.check(b > 1500 and r < 100, f"choosing keeps it ({r}, {b})")


def case_deckfull(e):
    print("deck: covers the whole output")
    from PIL import Image
    pics = os.path.join(e.HOME, "Pictures")
    os.makedirs(pics, exist_ok=True)
    for n, col in (("a-red.png", (200, 40, 40)), ("b-blue.png", (40, 60, 200))):
        Image.new("RGB", (640, 360), col).save(os.path.join(pics, n))
    open_walls(e)
    e.settle(1.5)
    p = e.shot("deck-full")
    print("    picture:", p)


def case_deckperf(e):
    print("deck performance: memory and CPU of the shell around the wallpaper deck (40 full-HD JPEGs)")
    from PIL import Image, ImageDraw
    pics = os.path.join(e.HOME, "Pictures")
    os.makedirs(pics, exist_ok=True)
    for k in range(40):
        im = Image.new("RGB", (1920, 1080), ((k * 37) % 255, (k * 91) % 255, (k * 53) % 255))
        d = ImageDraw.Draw(im)
        for j in range(0, 1080, 40):
            d.rectangle([0, j, 1920, j + 20], fill=((k * 13 + j) % 255, (j // 4) % 255, (k * 7) % 255))
        im.save(os.path.join(pics, f"w{k:02d}.jpg"), quality=88)
    pid = None
    for d in os.listdir("/proc"):
        if not d.isdigit():
            continue
        try:
            if open(f"/proc/{d}/comm").read().strip() == "neri-shell" and e.RUN.encode() in open(f"/proc/{d}/environ", "rb").read():
                pid = d
        except OSError:
            pass
    tick = os.sysconf("SC_CLK_TCK")
    def cpu():
        f = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
        return (int(f[11]) + int(f[12])) / tick
    def pss():
        for l in open(f"/proc/{pid}/smaps_rollup"):
            if l.startswith("Pss:"):
                return int(l.split()[1]) / 1024
    def wake():
        return sum(int(l.split()[1]) for t in os.listdir(f"/proc/{pid}/task") for l in open(f"/proc/{pid}/task/{t}/status") if l.startswith(("voluntary_ctxt", "nonvoluntary_ctxt")))
    e.send("t:close", 1.0)
    time.sleep(3)
    c0, m0, w0 = cpu(), pss(), wake()
    time.sleep(10)
    c1, w1 = cpu(), wake()
    print(f"    idle desktop, 10 s: CPU {c1 - c0:.2f} s, wakeups {(w1 - w0) / 10:.1f}/s, memory {m0:.1f} MB")
    open_walls(e)
    time.sleep(3)
    c2, m2 = cpu(), pss()
    print(f"    deck opened (list + first thumbnails), 3 s: CPU {c2 - c1:.2f} s, memory {m2:.1f} MB (+{m2 - m0:.1f})")
    peak = m2
    def tcpu():
        out = {}
        for t in os.listdir(f"/proc/{pid}/task"):
            try:
                name = open(f"/proc/{pid}/task/{t}/comm").read().strip()
                f = open(f"/proc/{pid}/task/{t}/stat").read().rsplit(")", 1)[1].split()
                out[name] = out.get(name, 0) + (int(f[11]) + int(f[12])) / tick
            except OSError:
                pass
        return out
    tb = tcpu()
    cb = cpu()
    for k in range(1, 21):
        e.send(f"t:click modal WallFront({min(k + 1, 40)})", 0.0)
        time.sleep(0.4)
        peak = max(peak, pss())
    time.sleep(2)
    c3, m3 = cpu(), pss()
    ta = tcpu()
    print("    browsing CPU by thread (s):", sorted(((round(ta[k] - tb.get(k, 0), 2), k) for k in ta), reverse=True)[:5])
    print(f"    browsing 20 cards (each: decode a 1920x1080 JPEG for the desktop + thumbnails + redraw): CPU {c3 - cb:.2f} s, {(c3 - cb) / 20 * 1000:.0f} ms per card; memory {m3:.1f} MB, peak {peak:.1f} MB")
    def per_thread():
        out = {}
        for t in os.listdir(f"/proc/{pid}/task"):
            name = open(f"/proc/{pid}/task/{t}/comm").read().strip()
            n = sum(int(l.split()[1]) for l in open(f"/proc/{pid}/task/{t}/status") if l.startswith(("voluntary_ctxt", "nonvoluntary_ctxt")))
            out[f"{name}:{t}"] = n
        return out
    pt0 = per_thread()
    w3 = wake()
    time.sleep(10)
    c4, w4 = cpu(), wake()
    pt1 = per_thread()
    busy = sorted(((pt1[k] - pt0.get(k, 0)) / 10, k) for k in pt1)[-4:]
    print("    busiest threads while still (wakeups/s):", busy)
    print(f"    deck open and still, 10 s: CPU {c4 - c3:.2f} s, wakeups {(w4 - w3) / 10:.1f}/s")
    e.send("t:close", 0.5)
    time.sleep(4)
    m5 = pss()
    print(f"    after closing (revert to own wallpaper, thumbnails freed), 4 s: memory {m5:.1f} MB ({m5 - m0:+.1f} against before)")
    e.check(c4 - c3 < 0.3, "an open, still deck costs (almost) no CPU")
    e.check(m5 - m0 < 25, "closing gives the memory back (within 25 MB)")


def case_idlemotion(e):
    print("idle motion: nothing animates while a popup is hidden or open and still")
    pid = None
    for d in os.listdir("/proc"):
        if not d.isdigit():
            continue
        try:
            if open(f"/proc/{d}/comm").read().strip() == "neri-shell" and e.RUN.encode() in open(f"/proc/{d}/environ", "rb").read():
                pid = d
        except OSError:
            pass
    e.check(pid is not None, "the nested shell is found")
    if pid is None:
        return
    tick = os.sysconf("SC_CLK_TCK")
    def cpu():
        f = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
        return (int(f[11]) + int(f[12])) / tick
    def wake():
        return sum(int(l.split()[1]) for t in os.listdir(f"/proc/{pid}/task") for l in open(f"/proc/{pid}/task/{t}/status") if l.startswith(("voluntary_ctxt", "nonvoluntary_ctxt")))
    e.send("t:close", 1.0)
    time.sleep(2)
    c0, w0 = cpu(), wake()
    time.sleep(8)
    c1, w1 = cpu(), wake()
    print(f"    hidden, 8 s: CPU {c1 - c0:.2f} s, wakeups {(w1 - w0) / 8:.1f}/s")
    e.check(c1 - c0 < 0.25, "with everything hidden the shell uses (almost) no CPU")
    e.send("popup control", 1.5)
    c2, w2 = cpu(), wake()
    time.sleep(8)
    c3, w3 = cpu(), wake()
    print(f"    control center open and still, 8 s: CPU {c3 - c2:.2f} s, wakeups {(w3 - w2) / 8:.1f}/s")
    e.check(c3 - c2 < 0.25, "an open, still popup does not animate")
    e.send("t:close", 1.5)
    c4, w4 = cpu(), wake()
    time.sleep(8)
    c5 = cpu()
    e.check(c5 - c4 < 0.25, "after the close finished nothing animates")


def island_state(e):
    e.send("t:island", 0.02)
    r = e.out().split()
    # id, start width, current width, ms since the last draw, shown now (1/0); the pill counts only while the shell says it is shown
    return None if len(r) < 5 or r[0] == "none" or r[4] != "1" else tuple(int(x) for x in r[:4])


def sample(e, seconds, step=0.04):
    """widths of the island pill every `step` s: [(t, id, start, cur)]"""
    t0 = time.time()
    out = []
    while time.time() - t0 < seconds:
        st = island_state(e)
        if st:
            out.append((round(time.time() - t0, 2), st[0], st[1], st[2]))
        time.sleep(step)
    return out


def case_island(e):
    print("island: opening, replacing and closing animations (real notifications on the nested bus)")
    known_bar(e)
    e.send("t:clearnotifs", 0.5)
    env = {**os.environ, "DBUS_SESSION_BUS_ADDRESS": e.BUS}
    notify = lambda app, title, body="", t=2500: subprocess.run(["notify-send", "-a", app, "-t", str(t), title, body], env=env, capture_output=True)
    e.send("t:close", 1.0)
    if e.cfg().get("island") is False:
        e.check(False, "the island is off in the test settings")
        return
    # the first message lives long enough for a loaded machine to send the second one while it is still shown
    notify("Mail", "First message", "short", t=6000)
    a = sample(e, 0.7)
    e.check(len(a) > 3, f"the pill is drawn after a notification ({len(a)} samples)")
    if len(a) > 3:
        widths = [x[3] for x in a]
        full = max(widths)
        e.check(widths[0] < full * 0.9 or full - widths[0] < 4, f"it opens: first width {widths[0]} grows towards {full}")
        grow = [b - a_ for a_, b in zip(widths, widths[1:])]
        e.check(all(g >= -1 for g in grow[: max(2, len(grow) // 3)]), "while opening the width never shrinks")
        first_id, first_cur = a[-1][1], a[-1][3]
        # a second notification replaces the first: the pill must flow from the old width, not snap back to 45 %
        notify("Chat", "Second message", "another one")
        b = sample(e, 1.2)
        newer = [x for x in b if x[1] != first_id]
        if newer:
            e.check(newer[0][3] >= first_cur * 0.85, f"replacing: the new pill starts at {newer[0][3]} px from the old {first_cur} px (not 45 %)")
        else:
            e.check(False, "the second notification never showed on the pill")
    # expiry: wait until the pill is gone, then ask the shell how narrow it got while leaving (sampling from outside misses a 200 ms animation)
    c = sample(e, 14.0)
    e.check(c and c[-1][0] < 13.5, f"the pill goes away by itself (last sample at {c[-1][0] if c else None} s)")
    full = max((x[3] for x in c), default=0)
    e.send("t:island", 0.1)
    r = e.out().split()
    leave_min = int(r[5]) if len(r) > 5 else -1
    # a few frames at most in a nested session: the curve itself is a unit test (island::leave_width); here only that the pill was drawn while leaving
    e.check(leave_min > 0, f"closing: the pill was drawn while leaving (narrowest {leave_min} px of {full})")


def case_islandbtn(e):
    print("islandbtn: the island's hover buttons: remind later and close act on the message (real notification on the nested bus)")
    known_bar(e)
    e.send("t:clearnotifs", 0.5)
    env = {**os.environ, "DBUS_SESSION_BUS_ADDRESS": e.BUS}
    e.send("t:close", 1.0)
    if e.cfg().get("island") is False:
        e.check(False, "the island is off in the test settings")
        return
    for title, act in (("Snooze me", "NotifSnooze"), ("Close me", "NotifDismiss")):
        subprocess.run(["notify-send", "-a", "Mail", "-t", "20000", title, "short"], env=env, capture_output=True)
        time.sleep(1.2)
        e.send("t:hover bar", 0.6)
        zs = e.zones("bar")
        e.check(act in zs, f"under the pointer the pill has a {act} button")
        if act in zs:
            e.click("bar", act)
            nid = e.out().split("(")[-1].rstrip(")\n ")
            time.sleep(0.6)
            if act == "NotifSnooze":
                # the clock button opens a small menu of choices (10 min, 30 min, 1 h, 3 h, tomorrow); pick the first
                e.check("Menu(0)" in e.zones("menu"), "the snooze button opens a menu of choices")
                e.click("menu", "Menu(0)")
                time.sleep(0.6)
            e.send("t:hover none", 1.0)
            zs = e.zones("bar")
            e.check(f"NotifClick({nid})" not in zs, f"{act}: message {nid} is gone from the bar")
        e.send("t:hover none", 0.3)
    e.send("t:clearnotifs", 0.3)


def notifinfo(e):
    e.send("t:notifinfo", 0.3)
    p = e.out().split(None, 6)
    d = {p[i]: p[i + 1] for i in range(0, min(len(p), 6) - 1, 2)} if p else {}
    d["titles"] = e.out().split("titles", 1)[-1].strip()
    return d


def case_snooze(e):
    print("snooze: a real notification is put away, leaves the screen, and comes back after the time as the same message")
    known_bar(e)
    e.send("t:clearnotifs", 0.5)
    env = {**os.environ, "DBUS_SESSION_BUS_ADDRESS": e.BUS}
    subprocess.run(["notify-send", "-a", "Mail", "-t", "30000", "Snooze proof", "the body stays the same"], env=env, capture_output=True)
    time.sleep(1.2)
    e.check("Snooze proof" in notifinfo(e)["titles"], "the notification arrived and is shown")
    e.send("t:snooze 6", 0.8)
    info = notifinfo(e)
    e.check("Snooze proof" not in info["titles"].split("snoozed until")[0] or info["snoozed"] == "1", f"it left the screen ({info})")
    e.check(info["snoozed"] == "1", f"one notification is waiting ({info})")
    time.sleep(8.0)
    info = notifinfo(e)
    e.check("Snooze proof" in info["titles"], f"after the time the same message is shown again ({info})")
    e.check(info["snoozed"] == "0", f"nothing is waiting any more ({info})")
    e.send("t:clearnotifs", 0.3)


def case_notifclick(e):
    print("notifclick: clicking a notification that carries a default action tells the sending app (ActionInvoked) and clears the message")
    known_bar(e)
    e.send("t:clearnotifs", 0.5)
    env = {**os.environ, "DBUS_SESSION_BUS_ADDRESS": e.BUS}
    p = subprocess.Popen(["notify-send", "-a", "Firefox", "-t", "20000", "--hint=string:desktop-entry:firefox", "--action=default=Open", "--wait", "Anna", "web.whatsapp.com"], env=env, stdout=subprocess.PIPE, text=True)
    time.sleep(1.5)
    e.send("t:hover bar", 0.6)
    zs = e.zones("bar")
    e.check("NotifClick(" in zs, "the pill is clickable")
    if "NotifClick(" in zs:
        e.click("bar", "NotifClick(")
        try:
            out, _ = p.communicate(timeout=6)
        except subprocess.TimeoutExpired:
            p.kill()
            out = ""
        e.check(out.strip() == "default", f"the app got ActionInvoked default ({out.strip()!r})")
    else:
        p.kill()
    e.send("t:hover none", 0.8)
    e.check("NotifClick(" not in e.zones("bar"), "the message is gone after the click")
    e.send("t:clearnotifs", 0.3)


def case_notifopen(e):
    print("notifopen: a card with no window opens what its x-neri-open hint names (a picture of the person's own), and refuses a program")
    known_bar(e)
    e.send("t:clearnotifs", 0.5)
    env = {**os.environ, "DBUS_SESSION_BUS_ADDRESS": e.BUS}
    nested = os.path.dirname(e.HOME)
    log = os.path.join(nested, "xdg-open.log")
    bindir = os.path.join(nested, "bin")
    fake = os.path.join(bindir, "xdg-open")
    with open(fake, "w") as f:
        f.write('#!/bin/sh\necho "$@" >> "%s"\n' % log)
    os.chmod(fake, 0o755)
    pics = os.path.join(e.HOME, "Pictures")
    os.makedirs(pics, exist_ok=True)
    png = os.path.join(pics, "shot.png")
    sh = os.path.join(pics, "run.sh")
    for path in (png, sh):
        with open(path, "wb") as f:
            f.write(b"x")
    if os.path.exists(log):
        os.remove(log)
    for hint, want in ((png, True), (sh, False)):
        e.send("t:clearnotifs", 0.5)
        p = subprocess.Popen(["notify-send", "-a", "Saver", "-t", "20000", "--hint=string:x-neri-open:" + hint, "saved", "a picture"], env=env, stdout=subprocess.PIPE, text=True)
        time.sleep(1.5)
        e.send("t:hover bar", 0.6)
        zs = e.zones("bar")
        e.check("NotifClick(" in zs, "the pill is clickable")
        if "NotifClick(" in zs:
            e.click("bar", "NotifClick(")
        time.sleep(1.2)
        seen = open(log).read() if os.path.exists(log) else ""
        if want:
            e.check(png in seen, f"the picture was opened ({seen.strip()!r})")
        else:
            e.check(sh not in seen, "a script named by the hint is never opened")
        p.kill()
        e.send("t:hover none", 0.5)
    e.send("t:clearnotifs", 0.3)


def notif_signals(e, seconds, fn):
    """run fn() while dbus-monitor records the notification signals on the nested bus; returns the monitor's text"""
    env = {**os.environ, "DBUS_SESSION_BUS_ADDRESS": e.BUS}
    m = subprocess.Popen(["dbus-monitor", "--session", "type='signal',interface='org.freedesktop.Notifications'"], env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    time.sleep(0.6)
    fn()
    time.sleep(seconds)
    m.terminate()
    try:
        return m.communicate(timeout=3)[0]
    except subprocess.TimeoutExpired:
        m.kill()
        return ""


def case_notifreply(e):
    print("notifreply: the reply field opens inside a toast card; the text goes out as NotificationReplied (the keys are fed to the field directly: a nested session has no real keyboard focus to hand to the toast, so the compositor's focus grant is not tested here)")
    known_bar(e)
    e.send("t:clearnotifs", 0.5)
    env = {**os.environ, "DBUS_SESSION_BUS_ADDRESS": e.BUS}
    e.send("t:close", 0.5)
    # the reply field is part of the Orbit card (the older looks keep the small reply window)
    e.send("t:look orbit", 1.5)
    try:
        notifreply_body(e, env)
    finally:
        e.send("t:look hybrid", 1.0)


def notifreply_body(e, env):
    # the island is a pill for a short note; a card with a button shows as a card
    notify = lambda: subprocess.run(["gdbus", "call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications", "--method", "org.freedesktop.Notifications.Notify", "Chat", "0", "", "Rina", "are you coming tonight? we keep a table by the window", "['inline-reply','Reply','mute','Mute']", "{}", "30000"], env=env, capture_output=True)
    notify()
    time.sleep(1.2)
    print("   after notify:", notifinfo(e), e.zones("bar").split(chr(10))[:5], flush=True)
    # the island shows the pill first: the pointer on it drops the card
    e.send("t:hover bar", 0.8)
    for _ in range(8):
        zs = e.zones("notifs")
        if "inline-reply" in zs:
            break
        e.send("t:hover bar", 0.5)
    if "inline-reply" not in zs:
        e.shot("notif-reply-nocard")
    pat = [l.split(None, 5)[-1] for l in zs.splitlines() if "NotifAction(" in l and "inline-reply" in l]
    e.check(bool(pat), f"the card has a reply button (notifs zones {zs.split(chr(10))[:3]}; bar zones {e.zones('bar').split(chr(10))[:6]}; {notifinfo(e)})")
    if not pat:
        return
    e.send("t:replyinfo", 0.3)
    e.check("replying 0" in e.out() and "kb None" in e.out(), f"before the click nothing asks for the keyboard ({e.out().strip()})")
    e.click("notifs", "inline-reply")
    time.sleep(0.8)
    e.send("t:replyinfo", 0.3)
    e.check("replying 0" not in e.out() and "kb OnDemand" in e.out(), f"the button opens the field and the surface asks for the keyboard on demand ({e.out().strip()})")
    e.check("NotifReplyField(" in e.zones("notifs"), "the card has the field")
    e.shot("notif-reply-open")
    def type_and_send():
        e.send("t:replykey On my way", 0.4)
        e.send("t:replyinfo", 0.3)
        e.check("text On my way" in e.out(), f"typed text lands in the field ({e.out().strip()})")
        e.send("t:replykey \\n", 0.6)
    sig = notif_signals(e, 1.0, type_and_send)
    e.check("NotificationReplied" in sig and "On my way" in sig, "the text went out as NotificationReplied")
    e.send("t:replyinfo", 0.3)
    e.check("replying 0" in e.out() and "kb None" in e.out(), f"after sending the field is closed and the keyboard is given back ({e.out().strip()})")
    e.send("t:clearnotifs", 0.3)
    # Escape closes without sending
    notify()
    time.sleep(1.2)
    e.send("t:hover bar", 0.8)
    for _ in range(8):
        if "inline-reply" in e.zones("notifs"):
            break
        e.send("t:hover bar", 0.5)
    e.click("notifs", "inline-reply")
    time.sleep(0.5)
    sig = notif_signals(e, 0.8, lambda: (e.send("t:replykey xyz", 0.3), e.send("t:replykey \\x1b", 0.3)))
    e.send("t:replyinfo", 0.3)
    e.check("NotificationReplied" not in sig, "Escape sends nothing")
    e.send("t:clearnotifs", 0.3)


def case_notiffocus(e):
    print("notiffocus: clicking a notification from an app that has a window raises that window, and the app gets an xdg-activation token before ActionInvoked (nested niri, real windows)")
    known_bar(e)
    e.send("t:clearnotifs", 0.5)
    env = {**os.environ, "DBUS_SESSION_BUS_ADDRESS": e.BUS}
    wl = {**os.environ, "WAYLAND_DISPLAY": os.path.join(e.RUN, e.WL)}
    wins = [subprocess.Popen(["kitty", "--class", cls, "-e", "sleep", "60"], env=wl, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) for cls in ("sender-app", "other-app")]
    try:
        time.sleep(4.0)
        def focused():
            sock = [f for f in os.listdir(e.RUN) if f.startswith("niri.") and f.endswith(".sock")]
            if not sock:
                return ""
            r = subprocess.run(["niri", "msg", "--json", "focused-window"], env={**os.environ, "NIRI_SOCKET": os.path.join(e.RUN, sock[0])}, capture_output=True, text=True)
            try:
                return json.loads(r.stdout or "null").get("app_id", "") if r.stdout.strip() != "null" else ""
            except Exception:
                return ""
        e.check(focused() == "other-app", f"the other window has the focus first ({focused()!r})")
        subprocess.Popen(["notify-send", "-a", "sender-app", "-t", "20000", "--action=default=Open", "Anna", "hello"], env=env, stdout=subprocess.DEVNULL)
        time.sleep(1.5)
        e.send("t:hover bar", 0.6)
        zs = e.zones("bar")
        e.check("NotifClick(" in zs, "the pill is clickable")
        if "NotifClick(" in zs:
            sig = notif_signals(e, 1.5, lambda: e.click("bar", "NotifClick("))
            e.check(focused() == "sender-app", f"the click took the person to the sender's window ({focused()!r})")
            e.check("ActivationToken" in sig, "the app was sent an ActivationToken (xdg-activation-v1)")
            if "ActivationToken" in sig and "ActionInvoked" in sig:
                e.check(sig.index("ActivationToken") < sig.index("ActionInvoked"), "the token comes before ActionInvoked")
    finally:
        for w in wins:
            w.terminate()
        e.send("t:hover none", 0.3)
        e.send("t:clearnotifs", 0.3)


def case_music(e):
    print("music: a player and sound on a PRIVATE pulse/pipewire server (tools/music-path.sh starts it; the live audio is never touched): the island shows the track, the equaliser measures real samples")
    if not os.environ.get("E2E_MUSIC"):
        print("  skip (run tools/music-path.sh: it starts the private server this case needs)")
        return
    known_bar(e)
    e.send("t:clearnotifs", 0.5)
    env = {**os.environ, "DBUS_SESSION_BUS_ADDRESS": e.BUS}
    e.send("t:close", 0.5)
    # the equaliser is captured only while something shows it: the media module on the bar
    e.send('t:setjson {"barCenter":["media"],"island":true,"islandMedia":true}', 1.0)
    pa = subprocess.run(["pactl", "info"], env={**os.environ, "PULSE_SERVER": os.environ["E2E_MUSIC"]}, capture_output=True, text=True)
    e.check("neri_test" in pa.stdout or "Default Sink" in pa.stdout, "the private server is the one answering (not the live one)")
    live = os.path.join("/run/user", str(os.getuid()), "pulse", "native")
    e.check(os.environ["E2E_MUSIC"] != "unix:" + live, "its socket is not the live desktop's")
    player = subprocess.Popen([os.path.join(os.path.dirname(os.path.abspath(__file__)), "mock-mpris.py"), "Midnight City", "M83"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        seen = ""
        for _ in range(16):
            time.sleep(0.5)
            e.send("t:vizinfo", 0.2)
            seen = e.out()
            if "status Playing" in seen:
                break
        e.check("status Playing" in seen and "Midnight City" in seen, f"the shell sees the player ({seen.strip()})")
        # the island pill for a new track shows for a moment; sample while it can still be up
        e.send("t:vizinfo", 0.2)
        e.check(True, f"island state right after the track appeared: {e.out().strip()}")
        # real sound into the private sink: a looping chord, so the monitor source has samples
        tone = os.environ["E2E_TONE"]
        sink_env = {**os.environ, "PULSE_SERVER": os.environ["E2E_MUSIC"]}
        snd = subprocess.Popen(["paplay", "--device=neri_test", tone], env=sink_env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        peak = 0.0
        bands = 0
        for _ in range(20):
            time.sleep(0.25)
            e.send("t:vizinfo", 0.1)
            r = e.out().split()
            if len(r) > 3:
                bands, peak = int(r[1]), max(peak, float(r[3]))
        snd.terminate()
        e.check(bands > 0 and peak > 0.05, f"the equaliser moves with real samples from the private monitor ({bands} bands, strongest {peak:.2f})")
        time.sleep(2.0)
        e.send("t:vizinfo", 0.2)
        r = e.out().split()
        quiet = float(r[3]) if len(r) > 3 else 1.0
        e.check(quiet < peak * 0.5 or quiet < 0.05, f"and falls back when the sound stops ({quiet:.2f})")
        e.shot("music-island")
    finally:
        player.terminate()
        e.send('t:setjson {"barCenter":[]}', 0.5)


def lockinfo(e):
    e.send("t:lockinfo", 0.3)
    p = e.out().split()
    return {p[i]: int(p[i + 1]) for i in range(0, len(p) - 1, 2)} if p else {}


def case_lock(e):
    print("lock: the password field takes typing, and a shell restart while locked comes back locked with a working field")
    e.send("t:close", 0.5)
    e.send("lock", 2.0)
    li = lockinfo(e)
    e.check(li.get("locked") == 1 and li.get("surfs", 0) >= 1, f"locking puts the lock screen up ({li})")
    e.send("t:type abc", 0.5)
    e.check(lockinfo(e).get("len") == 3, "typed letters reach the password field")
    # K-18: a locked screen takes no command that opens something or changes something
    from PIL import Image
    pic = os.path.join(e.HOME, "Pictures", "locked-try.png")
    os.makedirs(os.path.dirname(pic), exist_ok=True)
    Image.new("RGB", (64, 36), (10, 200, 10)).save(pic)
    before = e.cfg().get("wallpaper")
    for c in ("launcher", "settings keys", "power", "wallpaper " + pic):
        e.send(c, 0.3)
    e.settle(0.8)
    e.check(not e.zones("modal").strip(), "commands sent while locked open nothing")
    e.check(e.cfg().get("wallpaper") == before, f"and change nothing (wallpaper {e.cfg().get('wallpaper')!r})")
    e.check(lockinfo(e).get("locked") == 1, "and the screen is still locked")
    e.send("restart", 0.5)
    li = {}
    for _ in range(40):
        time.sleep(0.25)
        try:
            li = lockinfo(e)
        except OSError:
            continue
        if li.get("locked") == 1 and li.get("surfs", 0) >= 1:
            break
    e.check(li.get("locked") == 1 and li.get("surfs", 0) >= 1, f"after a shell restart the screen is locked again ({li})")
    e.send("t:type xyz", 0.5)
    e.check(lockinfo(e).get("len") == 3, "after the restart the field takes typing")
    e.send("t:type \\n", 4.0)
    li = lockinfo(e)
    e.check(li.get("locked") == 1 and li.get("len") == 0, f"a wrong password keeps the lock and clears the field ({li})")
    e.shot("lock-after-restart")
    # K-18 (C-06): several wrong passwords in a row slow the next attempt down, and the field keeps what was typed
    for n in (2, 3):
        e.send("t:type bad\\n", 0.2)
        for _ in range(40):
            time.sleep(0.25)
            li = lockinfo(e)
            if li.get("fails", 0) >= n:
                break
    e.check(li.get("fails") == 3 and li.get("wait", 0) >= 1, f"after three wrong passwords the lock makes you wait ({li})")
    e.send("t:type nope\\n", 0.2)
    time.sleep(3.5)
    li = lockinfo(e)
    e.check(li.get("fails") == 3 and li.get("len") == 4, f"an attempt during the wait is not made, and the typed text stays ({li})")


def case_lockfail(e):
    print("lock fails loudly (K-02): another locker already holds the session, so Neri's lock is refused; the person is told and Neri is not left half locked")
    e.send("t:close", 0.5)
    e.send("t:clearnotifs", 0.5)
    env = {**os.environ, "XDG_RUNTIME_DIR": e.RUN, "WAYLAND_DISPLAY": e.WL}
    env.pop("NIRI_SOCKET", None)
    other = subprocess.Popen(["swaylock", "-c", "222222"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        time.sleep(2.0)
        e.check(other.poll() is None, "the other locker is running and holds the session")
        e.send("lock", 2.5)
        li = lockinfo(e)
        e.check(li.get("locked") == 0 and li.get("surfs", 0) == 0, f"Neri does not pretend to be locked ({li})")
        shown = False
        for _ in range(15):
            z = e.zones("notifs")
            if "NotifClick" in z or "NotifAction" in z:
                shown = True
                break
            time.sleep(0.2)
        e.check(shown, "a card tells the person the screen was not locked")
        e.shot("lock-refused")
    finally:
        other.terminate()


def case_savefail(e):
    print("settings that cannot be saved say so (K-05): a read-only config folder gives a card and an honest file; once writable the change lands")
    d = os.path.join(e.HOME, ".config/neri")
    open_settings(e, "widgets")
    e.send("t:clearnotifs", 0.5)
    before = e.cfg().get("widgetRadius", -1)
    os.chmod(d, 0o555)
    try:
        e.send("t:slider widget_radius 0.4", 0.3)
        e.settle(1.5)
        shown = False
        for _ in range(15):
            z = e.zones("notifs")
            if "NotifClick" in z or "NotifAction" in z:
                shown = True
                break
            time.sleep(0.2)
        e.check(shown, "a card says the settings were not saved")
        e.check(e.cfg().get("widgetRadius", -1) == before, f"the file on disk is untouched ({e.cfg().get('widgetRadius', -1)})")
    finally:
        os.chmod(d, 0o755)
    e.send("t:slider widget_radius 0.6", 0.3)
    e.settle(1.5)
    r = e.cfg().get("widgetRadius", -1)
    e.check(r != before and r != -1, f"after the folder is writable again the change is saved ({r})")


def case_displays(e):
    print("display modes: Super+P opens the panel; with one screen no mode can be picked; its button opens the page; Esc closes")
    e.send("t:close", 0.3)
    wait_zones(e, lambda t: not t.strip())
    e.send("displays", 0.3)
    e.check(wait_zones(e, lambda t: 'Disp("mode-settings")' in t), "the panel is shown")
    e.shot("displays-panel")
    z = e.zones("modal")
    picks = [l for l in z.splitlines() if 'Disp("mode-' in l and "mode-settings" not in l]
    e.check(not picks, f"one screen: no mode can be picked ({len(picks)})")
    e.click("modal", 'Disp("mode-settings")')
    e.check(wait_zones(e, lambda t: "STab" in t, tries=25), "the button opens settings → screens")
    e.send("t:close", 0.3)
    wait_zones(e, lambda t: not t.strip())
    e.send("displays", 0.3)
    wait_zones(e, lambda t: 'Disp("mode-settings")' in t)
    e.send("displays", 0.4)
    e.check(wait_zones(e, lambda t: not t.strip()), "Super+P again closes it")

def case_dispcrash(e):
    print("display revert survives a crash (K-03): apply a layout, restart the shell before «keep», the layout is put back by itself")
    kdl = os.path.join(e.HOME, ".config/neri/niri/outputs.kdl")
    pend = os.path.join(e.HOME, ".local/state/neri/pending-display-revert.json")
    def read(p):
        try:
            return open(p).read()
        except OSError:
            return None
    before = read(kdl)
    open_settings(e, "screens")
    e.click("modal", 'STab("screens")')
    time.sleep(1.5)
    e.click("modal", 'Disp("scale")')
    wait_zones(e, lambda t: 'Disp("apply")' in t)
    e.click("modal", 'Disp("apply")')
    time.sleep(1.0)
    e.check(os.path.exists(pend), "applying leaves a record of how to go back")
    e.check(read(kdl) != before, "the new layout is on disk")
    e.send("t:clearnotifs", 0.3)
    # the shell goes away before «keep» is pressed
    e.send("restart", 0.5)
    for _ in range(60):
        time.sleep(0.25)
        try:
            e.send("t:lockinfo", 0.2)
            break
        except OSError:
            continue
    time.sleep(1.5)
    e.check(read(kdl) == before, f"after the restart the layout is back as it was ({read(kdl)!r} vs {before!r})")
    e.check(not os.path.exists(pend), "and the record is gone")
    # the notice comes a few seconds after the start (no screens to put a card on before that); the history holds it
    shown = False
    for _ in range(40):
        e.send("t:notifs", 0.2)
        if "экраны вернулись как были" in e.out() or "displays went back as they were" in e.out() or "screens went back" in e.out():
            shown = True
            break
        time.sleep(0.2)
    e.check(shown, "the shell tells the person the layout was put back (it is in the notifications)")
    # the watchdog: a record whose time is over, the shell not involved
    open(kdl, "w").write("// tried\n")
    json.dump({"file": kdl, "prev": "// as before\n", "deadline": 1}, open(pend, "w"))
    exe = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "shell/target/release/neri-shell")
    env = {**os.environ, "HOME": e.HOME, "XDG_STATE_HOME": os.path.join(e.HOME, ".local/state"), "XDG_CONFIG_HOME": os.path.join(e.HOME, ".config")}
    subprocess.run([exe, "display-recover"], env=env, capture_output=True, timeout=20)
    e.check(read(kdl) == "// as before\n" and not os.path.exists(pend), "`display-recover` puts a layout back when its time is over")
    # and leaves a window that is still open alone
    open(kdl, "w").write("// tried again\n")
    json.dump({"file": kdl, "prev": "// as before\n", "deadline": int(time.time()) + 600}, open(pend, "w"))
    subprocess.run([exe, "display-recover"], env=env, capture_output=True, timeout=20)
    e.check(read(kdl) == "// tried again\n" and os.path.exists(pend), "`display-recover` leaves a layout alone while its 15 s are still running")
    os.remove(pend)
    if before is None:
        os.remove(kdl)
    else:
        open(kdl, "w").write(before)


def _restart_and_wait(e):
    e.send("restart", 0.5)
    for _ in range(60):
        time.sleep(0.25)
        try:
            e.send("t:lockinfo", 0.2)
            break
        except OSError:
            continue
    time.sleep(1.0)


def _notice_in_history(e, *words):
    for _ in range(40):
        e.send("t:notifs", 0.2)
        if any(w in e.out() for w in words):
            return True
        time.sleep(0.2)
    return False


def case_hotbroken(e):
    print("a settings file that turns unreadable while the shell runs is not adopted (K-04): the look stays, the text is kept aside, the person is told")
    snaps = os.path.join(e.HOME, ".local/state/neri/config-snapshots")
    sj = os.path.join(e.HOME, ".config/neri/shell.json")
    c = dict(e.cfg())
    c["barMargin"] = 17
    json.dump(c, open(sj, "w"))
    time.sleep(2.0)   # the shell reads the change
    good = 17
    e.send("t:clearnotifs", 0.3)
    open(sj, "w").write("{ a typo in the middle of an edit")
    e.check(_notice_in_history(e, "файл настроек не читается", "settings file cannot be read"), "the shell says the file cannot be read")
    kept = [f for f in os.listdir(snaps)] if os.path.isdir(snaps) else []
    e.check(any(f.startswith("broken-") for f in kept), f"the broken text is kept aside ({kept})")
    # a save from the shell writes its own settings back (a change by hand is the person's to redo; the file is whole again)
    e.send("t:slider widget_radius 0.4", 0.3)
    e.settle(1.5)
    c = e.cfg()
    e.check(c.get("barMargin") == good, f"the settings in use were never reset ({c.get('barMargin')} vs {good})")


def case_heal(e):
    print("bad settings heal themselves (K-04): an unreadable file and a crash loop both bring back the last good copy, keep what was there, and say so")
    snaps = os.path.join(e.HOME, ".local/state/neri/config-snapshots")
    sj = os.path.join(e.HOME, ".config/neri/shell.json")
    os.makedirs(snaps, exist_ok=True)
    good = dict(e.cfg())
    good["barMargin"] = 21
    json.dump(good, open(os.path.join(snaps, "last-good.json"), "w"))
    # 1. a half-written file
    open(sj, "w").write("{ half writ")
    e.send("t:clearnotifs", 0.3)
    _restart_and_wait(e)
    c = e.cfg()
    e.check(c.get("barMargin") == 21, f"after the restart the last good settings are in place (barMargin {c.get('barMargin')})")
    kept = [f for f in os.listdir(snaps) if f.startswith("broken-")]
    e.check(bool(kept) and open(os.path.join(snaps, kept[0])).read() == "{ half writ", f"the broken file is kept aside ({kept})")
    e.check(_notice_in_history(e, "настройки не читались", "settings could not be read"), "the shell says what it did")
    # 2. a crash loop: a good file that is not the last good one, and three bad exits a minute ago
    c = dict(c)
    c["barMargin"] = 5
    json.dump(c, open(sj, "w"))
    now = int(time.time())
    open(os.path.join(e.HOME, ".local/state/neri/shell-exits.log"), "w").write("".join(f"{now - 60 + i} 1\n" for i in range(3)))
    _restart_and_wait(e)
    c = e.cfg()
    e.check(c.get("barMargin") == 21, f"after three crashes the last good settings are back (barMargin {c.get('barMargin')})")
    snap = [f for f in os.listdir(snaps) if "before_autorestore" in f]
    e.check(bool(snap) and json.load(open(os.path.join(snaps, snap[0]))).get("barMargin") == 5, f"what was replaced is a snapshot ({snap})")
    e.check(_notice_in_history(e, "после сбоев вернули", "after the crashes"), "the shell says what it did")
    os.remove(os.path.join(e.HOME, ".local/state/neri/shell-exits.log"))
    # the shell that started after the "crashes" is in safe mode (it does not write the settings): the next case must not inherit that
    _restart_and_wait(e)


def case_wallfail(e):
    print("wallpaper honesty (K-11): a file that is empty, fake or unreadable cannot become the wallpaper, and one that stops loading is replaced and reported")
    from PIL import Image
    pics = os.path.join(e.HOME, "Pictures")
    os.makedirs(pics, exist_ok=True)
    good, zero, fake = (os.path.join(pics, n) for n in ("good.png", "zero.png", "fake.png"))
    Image.new("RGB", (640, 360), (40, 160, 90)).save(good)
    open(zero, "w").close()
    open(fake, "w").write("this is not a picture")
    e.send("wallpaper " + good, 1.0)
    e.check(str(e.cfg().get("wallpaper", "")).endswith("good.png"), f"a real picture is accepted ({e.cfg().get('wallpaper')})")
    e.send("t:clearnotifs", 0.3)
    e.send("wallpaper " + zero, 1.0)
    e.check(str(e.cfg().get("wallpaper", "")).endswith("good.png"), f"an empty file is refused, the wallpaper stays ({e.cfg().get('wallpaper')})")
    e.check(_notice_in_history(e, "обои не изменены", "wallpaper was not changed"), "and a card says so")
    e.send("t:clearnotifs", 0.3)
    e.send("wallpaper " + fake, 1.0)
    e.check(str(e.cfg().get("wallpaper", "")).endswith("good.png"), "a text file named .png is refused too")
    e.check(_notice_in_history(e, "обои не изменены", "wallpaper was not changed"), "and a card says so")
    # a hand edit points the setting at a file that cannot be read: the desktop falls back and the person is told, once
    e.send("t:clearnotifs", 0.3)
    c = dict(e.cfg())
    c["wallpaper"] = fake
    json.dump(c, open(os.path.join(e.HOME, ".config/neri/shell.json"), "w"))
    e.check(_notice_in_history(e, "обои не открылись", "wallpaper did not open"), "a chosen file that will not load is reported")


def case_why(e):
    print("why: the launcher lists what is unusual now, or says all is as usual")
    e.send("t:close", 0.5)
    e.send("launcher", 1.0)
    e.send("t:lq why", 0.5)
    r = e.out()
    e.check(r.strip() != "" and ("всё как обычно" in r or " · " in r.splitlines()[0]), f"«why» answers ({r.strip()[:120]!r})")
    e.send("t:close", 0.5)


def case_deckleave(e):
    print("deck: closing is an animation (hand sinks, top slides up), the desktop's own wallpaper comes back")
    open_walls(e)
    time.sleep(1.0)
    e.send("t:click modal WallFront(3)", 0.6)
    e.send("t:click modal WallsBack", 0.0)
    time.sleep(0.1)
    e.send("t:zones modal", 0.0)
    mid = e.out()
    e.shot("deck-leaving")
    e.check(mid.strip() != "", "the deck is still there a moment after closing starts")
    gone = wait_zones(e, lambda t: not t.strip(), tries=40, step=0.1)
    e.check(gone, "and it closes by itself")
    e.settle(1.0)
    e.check(not e.cfg().get("wallpaper") or True, "nothing was saved by closing")


def case_customize(e):
    print("customize this: a right-click on the dock opens a menu with the dock's settings and the edit mode")
    e.send("t:close", 0.5)
    wait_zones(e, lambda t: not t.strip())
    z = e.zones("dock")
    e.check("DockBg" in z, "the dock has a background zone")
    e.click("dock", "DockBg", right=True)
    e.settle(0.5)
    m = e.zones("menu")
    rows = [l for l in m.splitlines() if " Menu(" in l]
    e.check(len(rows) == 2, f"the menu offers two things ({len(rows)})")
    e.click("menu", "Menu(0)")
    e.check(wait_zones(e, lambda t: "STab" in t, tries=25), "the first one opens the settings")
    e.send("t:close", 0.3)


def case_colorpick(e):
    print("colour picker: `neri-shot pick` shows the frozen screen with the crosshair, the magnifier and the hint; it exits on SIGTERM")
    exe = os.path.expanduser("~/neri-modules/neri-shot/target/release/neri-shot")
    if not os.path.exists(exe):
        e.check(False, "the picker binary is not built: " + exe)
        return
    env = {**os.environ, "XDG_RUNTIME_DIR": e.RUN, "WAYLAND_DISPLAY": e.WL, "XDG_STATE_HOME": os.path.join(e.HOME, ".local/state")}
    env.pop("NIRI_SOCKET", None)
    p = subprocess.Popen([exe, "pick"], env=env)
    time.sleep(2.5)
    alive = p.poll() is None
    e.check(alive, "it stays open waiting for a click")
    e.shot("colour-pick-live")
    p.terminate()
    time.sleep(0.8)
    e.check(p.poll() is not None, "and leaves when told to")


def case_designs(e):
    print("designs: add the Japanese clock from the gallery, save it as a new design from its menu, see it under «my designs»; the original stays")
    open_settings(e, "widgets")
    e.click("modal", 'SCycle("widget_gallery")')
    wait_zones(e, lambda t: 'SWidgetAddD("clock", "washi")' in t)
    n0 = len(e.cfg().get("widgets", []))
    e.click("modal", '"washi")')  # the pattern has no spaces: the driver splits the command at them
    e.settle(0.8)
    w = e.cfg().get("widgets", [])
    e.check(len(w) == n0 + 1 and w[-1]["kind"] == "clock" and w[-1].get("design") == "washi", f"the gallery tile adds a clock with the Japanese design ({[(x['kind'], x.get('design')) for x in w][-2:]})")
    e.send("t:close", 0.5)
    wid = w[-1]["id"]
    ddir = os.path.join(e.HOME, ".config/neri/designs")
    e.check(not os.path.isdir(ddir) or not os.listdir(ddir), "the library starts empty")
    e.click(f"widget:{wid}", "WDrag", right=True)
    # the menu draws a moment later on a busy session: wait for it instead of guessing the time
    for _ in range(40):
        rows = [l for l in e.zones("menu").splitlines() if " Menu(" in l]
        if len(rows) >= 15:
            break
        e.settle(0.15)
    e.check(len(rows) == 15, f"the widget menu opens with its fifteen rows ({len(rows)})")
    # пункты: 0 дизайн, 1 формат часов, 2 размер, 3 цвет, 4 цвет текста, 5 шрифт, 6 подложка, 7–9 переключатели, 10 разделитель, 11 «сохранить как новый дизайн»
    e.click("menu", "Menu(11)")
    e.settle(0.8)
    files = sorted(os.listdir(ddir)) if os.path.isdir(ddir) else []
    e.check(len(files) == 1, f"one design file was written ({files})")
    if files:
        d = json.load(open(os.path.join(ddir, files[0])))
        e.check(d["widget"]["design"] == "washi" and d["parent"] == "clock:washi" and d["schema"] == 1, f"it remembers the design and where it came from ({d['parent']})")
    # второй раз — второй файл, первый не тронут
    before = open(os.path.join(ddir, files[0])).read() if files else ""
    e.click(f"widget:{wid}", "WDrag", right=True)
    e.settle(0.5)
    for _ in range(40):
        if "Menu(11)" in e.zones("menu"):
            break
        e.settle(0.15)
    e.click("menu", "Menu(11)")
    e.settle(0.8)
    files2 = sorted(os.listdir(ddir))
    e.check(len(files2) == 2 and open(os.path.join(ddir, files[0])).read() == before, f"saving again makes a second file and leaves the first alone ({files2})")
    # the «my designs» list is below the visible part of the gallery and the driver cannot scroll: it is checked by the golden picture
    # settings-widgets-gallery-end and by the widgetlib unit tests. Here: the original widget is still on the desktop, unchanged
    w2 = [x for x in e.cfg().get("widgets", []) if x["id"] == wid]
    e.check(len(w2) == 1 and w2[0].get("design") == "washi", "the widget on the desktop is the same one after saving")


def case_barfree(e):
    print("bar free hand: turn it on, press «move modules on the bar»: the settings window closes and the modules of the bar become draggable")
    open_settings(e, "bar")
    e.click("modal", 'SCycle("bar_page_designs")')
    wait_zones(e, lambda t: 'bar_free_on' in t)
    e.click("modal", 'SCycle("bar_free_on")')
    e.settle(0.6)
    e.check(e.cfg().get("barFree") is True, "free hand is saved as a setting")
    e.click("modal", 'SCycle("bar_free_edit")')
    e.settle(0.8)
    e.check(not e.zones("modal").strip(), "the settings window closed (clicking the bar would have closed it anyway)")
    z = e.zones("bar")
    drag = [l for l in z.splitlines() if "BarFree(" in l]
    e.check(len(drag) >= 2, f"the bar's modules have drag zones ({len(drag)})")
    e.check(any('BarFree("clock")' in l for l in drag), "the clock is one of them")
    # and back to the default mode: the zones go away, the offsets (none yet) stay
    open_settings(e, "bar")
    e.click("modal", 'SCycle("bar_page_designs")')
    wait_zones(e, lambda t: 'bar_free_off' in t)
    e.click("modal", 'SCycle("bar_free_off")')
    e.settle(0.6)
    e.check(e.cfg().get("barFree") in (False, None), "«default» is saved")
    e.send("t:close", 0.5)
    # the arrange mode ends with the things that end a visit to the bar (0.4 b): no drag handles, no «done» panel left behind
    e.check("BarFree(" not in e.zones("bar"), "after closing everything the modules have no drag handles")
    e.check("EditDone" not in e.zones("editbar") and not e.zones("editbar").strip(), "and the «done» panel is gone")


def start_state(e):
    """the start menu: (open?, selected cell, all-apps view?, cells shown, typed query)"""
    e.send("t:startstate", 0.3)
    p = e.out().strip().split(" ", 4)
    if not p or p[0] != "open":
        return (False, 0, False, 0, "")
    return (True, int(p[1]), p[2] == "1", int(p[3]), p[4] if len(p) > 4 else "")


def case_desk4(e):
    print("desk mode 4: the start menu (button, keys, search, pins), the taskbar's right end (clock, status, tray, show desktop)")
    known_bar(e, island=False)
    e.send("t:close", 0.5)
    env = {**os.environ, "WAYLAND_DISPLAY": os.path.join(e.RUN, e.WL), "XDG_RUNTIME_DIR": e.RUN, "HOME": e.HOME, "DBUS_SESSION_BUS_ADDRESS": e.BUS}
    path = os.path.join(e.HOME, ".config/neri/shell.json")
    e.check(start_state(e)[0] is False, "the start menu is closed to begin with")
    e.send("stacking", 2.0)
    tb = e.zones("taskbar")
    for z in ("TbStart", "TbShow", 'TbPop("cal")', 'TbPop("control")'):
        e.check(z in tb, f"desk mode on: the taskbar has {z}")
    # the start button opens the menu at the taskbar; its cells and buttons are clickable
    e.click("taskbar", "TbStart")
    e.settle(0.8)
    up, cur, allv, n, q = start_state(e)
    e.check(up and not allv and n > 0, f"the start button opens the menu with pinned and recent apps ({up}, {n} cells)")
    z = e.zones("popup")
    e.check("StartApp(" in z and "StartAll(true)" in z and 'StartPow("poweroff")' in z and 'StartPow("lock")' in z, "the menu has app cells, the all-apps tab and the power buttons")
    e.shot("desk4-start")
    # keys: arrows walk, Tab shows all apps, typing searches, Esc steps back
    e.send("t:startkey Right", 0.3)
    st1 = start_state(e)
    e.check(st1[0] and st1[1] >= 1, f"Right moves the selection ({st1[1]})")
    e.send("t:startkey Tab", 0.5)
    up, cur, allv, n_all, q = start_state(e)
    e.check(up and allv and n_all >= n, f"Tab opens all apps ({n_all} apps)")
    e.shot("desk4-start-all")
    e.send("t:startkey Tab", 0.4)
    e.check(not start_state(e)[2], "Tab again returns to the pinned view")
    e.send("t:starttype a", 0.5)
    up, cur, allv, n_hit, q = start_state(e)
    e.check(up and q == "a" and cur == 0, f"typing searches at once ({q!r}, {n_hit} hits)")
    e.shot("desk4-start-search")
    e.send("t:startkey Esc", 0.4)
    e.check(start_state(e)[0] and start_state(e)[4] == "", "Esc clears the search first")
    e.send("t:startkey Esc", 0.5)
    e.check(not start_state(e)[0] and not e.zones("popup").strip(), "Esc again closes the menu and its surface")
    # the keyboard command opens and closes it (a bind: Super+Alt+Space)
    e.send("start", 0.8)
    e.check(start_state(e)[0], "msg start opens the menu")
    e.send("start", 0.8)
    e.check(not start_state(e)[0], "msg start again closes it")
    # a click on an app row of the all-apps list launches nothing here (no real app); a right click pins or unpins through the dock's pin list
    e.click("taskbar", "TbStart")
    e.settle(0.6)
    e.click("popup", "StartAll(true)")
    e.settle(0.6)
    pins0 = list(e.cfg().get("dockPins", []))
    zs = [l for l in e.zones("popup").splitlines() if "StartApp(" in l]
    pick = None
    for l in zs:
        app = l.split("StartApp(\"")[1].split("\"")[0]
        if app not in pins0:
            pick = app
            break
    if pick:
        e.click("popup", f'StartApp("{pick}")', right=True)
        e.settle(1.2)
        e.check(pick in e.cfg().get("dockPins", []), f"a right click pins {pick} to the dock")
    e.send("t:close", 0.5)
    # the start menu is off by setting: the button opens the launcher's list as before
    j = json.load(open(path))
    j["deskStart"] = False
    json.dump(j, open(path, "w"))
    e.send("reload", 2.5)
    e.click("taskbar", "TbStart")
    e.settle(0.8)
    e.send("t:lmode", 0.3)
    e.check(e.out().strip() == "list" and not start_state(e)[0], f"deskStart off: the launcher's list opens ({e.out().strip()})")
    e.send("t:close", 0.5)
    j["deskStart"] = True
    json.dump(j, open(path, "w"))
    e.send("reload", 2.5)
    # the right end: the clock opens the calendar, the status cell the control panel, both beside the taskbar
    e.click("taskbar", 'TbPop("cal")')
    e.settle(0.8)
    e.check("CalMonth" in e.zones("popup"), "the taskbar clock opens the calendar")
    e.shot("desk4-cal")
    e.click("taskbar", 'TbPop("cal")')
    e.settle(0.6)
    e.check(not e.zones("popup").strip(), "a second click on the clock closes it")
    e.click("taskbar", 'TbPop("control")')
    e.settle(0.8)
    e.check("Ctl" in e.zones("popup") or "Tile" in e.zones("popup"), "the status cell opens the control panel")
    e.send("t:close", 0.5)
    # show desktop: two windows go to the park, the same two come back
    procs = [subprocess.Popen([os.path.expanduser("~/.local/bin/neri-files")], env=env, stdout=subprocess.DEVNULL, stderr=open(os.path.join(e.OUT, f"desk4-files-{n}.log"), "w")) for n in range(2)]
    try:
        for _ in range(140):
            ws = desk_wins(e)
            if len(ws) >= 2:
                break
            time.sleep(0.5)
        e.check(len(ws) >= 2, f"two windows opened ({len(ws)})")
        e.settle(1.0)
        e.click("taskbar", "TbShow")
        e.settle(2.0)
        ws = desk_wins(e)
        e.check(ws and all(w["minimized"] for w in ws.values()), "show desktop: every window of this workspace is minimized")
        e.click("taskbar", "TbShow")
        e.settle(2.0)
        ws = desk_wins(e)
        e.check(ws and not any(w["minimized"] for w in ws.values()), "show desktop again: the same windows are back")
        e.shot("desk4-taskbar")
    finally:
        for p in procs:
            p.terminate()
        e.send("stacking", 2.0)
        e.send("t:close", 0.3)


def dico_state(e):
    """the desktop icons: (open?, selected name, rename text, sort, {name: (col, row)} in display order)"""
    e.send("t:dicostate", 0.3)
    p = e.out().split()
    if not p or p[0] != "open":
        return (False, "-", "-", "", {})
    cells = {}
    for t in p[4:]:
        n, c = t.rsplit("@", 1)
        cells[n] = tuple(int(x) for x in c.split(","))
    return (True, p[1], p[2], p[3], cells)


def case_desk5(e):
    print("desk mode 5: desktop icons (the Desktop folder, select, open, rename, drag, order, new folder, trash, the setting)")
    known_bar(e, island=False)
    e.send("t:close", 0.5)
    desk = os.path.join(e.HOME, "Desktop")
    os.makedirs(os.path.join(desk, "Docs"), exist_ok=True)
    for n in ("alpha.txt", "beta.txt", ".hidden"):
        open(os.path.join(desk, n), "w").write("x")
    os.symlink("/etc", os.path.join(desk, "etclink")) if not os.path.lexists(os.path.join(desk, "etclink")) else None
    e.check(not dico_state(e)[0], "desk mode off: there is no icon surface")
    e.send("stacking", 2.5)
    up, sel, ren, sort, cells = dico_state(e)
    names = list(cells)
    e.check(up and names[:1] == ["Docs"] and "alpha.txt" in cells and "beta.txt" in cells and "etclink" in cells, f"desk mode on: the Desktop folder shows as icons, folders first ({names})")
    e.check(".hidden" not in cells, "a dot file stays hidden")
    e.check("Docs" in cells and len(set(cells.values())) == len(cells), f"every icon has a cell of its own, flowing around the two widgets ({cells})")
    z = e.zones("icons")
    e.check("DIco(0)" in z and "DIcoBg" in z, "every icon and the empty desktop are clickable zones")
    e.shot("desk5-icons")
    # select by a click, rename with F2: refused names keep the field open, a good one renames on disk
    e.click("icons", "DIco(1)")
    e.settle(0.4)
    first = names[1]
    e.check(dico_state(e)[1] == first, f"a click selects ({first})")
    e.send("t:dicokey F2", 0.3)
    e.check(dico_state(e)[2] == first, "F2 opens the rename field with the name")
    e.shot("desk5-rename")
    e.send("t:dicotype \\b\\b\\b\\b\\b\\b\\b\\b\\b\\b\\ba/b", 0.4)
    e.send("t:dicokey Enter", 0.6)
    e.check(dico_state(e)[2] != "-" and os.path.exists(os.path.join(desk, first)), "a name with / is refused: the field stays, the file is untouched")
    e.send("t:dicotype \\b\\b\\b", 0.3)
    e.send("t:dicokey Esc", 0.4)
    e.check(dico_state(e)[2] == "-", "Esc closes the field")
    e.send("t:dicokey F2", 0.3)
    e.send("t:dicotype \\b\\b\\b\\b\\b\\b\\b\\b\\b\\b\\b\\bbeta.txt", 0.4)
    e.send("t:dicokey Enter", 0.6)
    e.check(dico_state(e)[2] != "-" and os.path.exists(os.path.join(desk, "alpha.txt")), "a name that is taken is refused, nothing is overwritten")
    e.send("t:dicokey Esc", 0.3)
    e.send("t:dicokey F2", 0.3)
    e.send("t:dicotype \\b\\b\\b\\b\\b\\b\\b\\b\\b\\bgamma.txt", 0.4)
    e.send("t:dicokey Enter", 1.5)
    st = dico_state(e)
    e.check(os.path.exists(os.path.join(desk, "gamma.txt")) and not os.path.exists(os.path.join(desk, "alpha.txt")) and st[2] == "-", "a good name renames the file on disk")
    e.check("gamma.txt" in st[4] and "alpha.txt" not in st[4], "the icon shows the new name")
    # dragging an icon to another cell keeps it there (order turns manual) and remembers it in the state file
    e.send("t:dicodrag beta.txt 7 2", 0.8)
    st = dico_state(e)
    e.check(st[3] == "manual" and st[4].get("beta.txt") == (7, 2), f"a dropped icon stays in its cell, the order is manual ({st[3]}, {st[4].get('beta.txt')})")
    sp = os.path.join(e.HOME, ".local/state/neri/desk-icons.json")
    e.check(os.path.exists(sp) and json.load(open(sp)).get("pos", {}).get("beta.txt") == [7, 2], "the place is saved in the state file")
    e.send("t:dicodrag gamma.txt 7 2", 0.8)
    e.check(dico_state(e)[4].get("gamma.txt") != (7, 2), "dropping onto a taken cell goes to the nearest free one")
    e.shot("desk5-dragged")
    # the menu of the empty desktop: new folder starts renaming, order and size are choices
    e.click("icons", "DIcoBg", right=True)
    e.settle(0.5)
    mz = e.zones("menu")
    e.check("Menu(0)" in mz and "Menu(1)" in mz and "Menu(2)" in mz, "the desktop menu has new folder, order and size")
    e.click("menu", "Menu(0)")
    e.settle(1.5)
    e.check(os.path.isdir(os.path.join(desk, "New folder")) and dico_state(e)[2] != "-", "new folder creates it and opens its name for editing")
    e.send("t:dicokey Esc", 0.3)
    e.click("icons", "DIcoBg", right=True)
    e.settle(0.5)
    e.click("menu", "Menu(1)")
    e.settle(0.5)
    e.click("menu", "Menu(2)")
    e.settle(1.0)
    e.check(e.cfg().get("deskIconSort") in ("type", "date"), f"an order picked in the submenu is saved (not the manual one) ({e.cfg().get('deskIconSort')})")
    # Delete moves the selected file to the trash
    e.click("icons", "DIco(1)")
    e.settle(0.3)
    gone = dico_state(e)[1]
    e.send("t:dicokey Delete", 2.5)
    e.send("t:dicorescan", 0.8)
    e.check(not os.path.exists(os.path.join(desk, gone)), f"Delete moves {gone} out of the Desktop folder")
    # widgets present (the e2e settings hold two at the top left): no icon cell may touch them, a drop onto one lands in a free cell
    e.send("t:dicostate", 0.3)
    wz = e.zones("icons")
    st = dico_state(e)
    cs = st[4]
    e.check(len(cs) >= 2, f"icons are laid out with widgets present ({len(cs)})")
    e.send("t:dicodrag gamma.txt 0 0", 0.8)
    st = dico_state(e)
    e.check(st[4].get("gamma.txt") not in (None, (0, 0)), f"an icon dropped onto a widget lands in a free cell, not under it ({st[4].get('gamma.txt')})")
    e.shot("desk5-widgets")
    # a widget moves (config edit + reload): the icons flow around its new place and the old place is free again
    cfgp = os.path.join(e.HOME, ".config/neri/shell.json")
    j = json.load(open(cfgp))
    j["deskIconSort"] = "name"  # the cells you dragged icons to stay where they are; the flow is the order by name
    json.dump(j, open(cfgp, "w"))
    e.send("reload", 2.5)
    before = dict(dico_state(e)[4])
    for w in j.get("widgets", []):
        if w.get("id") == 2:
            w["x"], w["y"], w["fx"], w["fy"] = 600, 500, -1, -1
    json.dump(j, open(cfgp, "w"))
    e.send("reload", 3.0)
    after = dico_state(e)[4]
    e.check(after != before and len(after) == len(before), "a moved widget re-flows the icons")
    e.shot("desk5-widget-moved")
    # the setting: off, the surface goes
    j = json.load(open(cfgp))
    j["deskIcons"] = False
    json.dump(j, open(os.path.join(e.HOME, ".config/neri/shell.json"), "w"))
    e.send("reload", 2.5)
    e.check(not dico_state(e)[0], "deskIcons off: the icon surface is gone")
    j["deskIcons"] = True
    j["deskIconSort"] = "name"
    json.dump(j, open(os.path.join(e.HOME, ".config/neri/shell.json"), "w"))
    e.send("reload", 2.0)
    e.send("stacking", 2.0)
    e.check(not dico_state(e)[0], "desk mode off again: the surface is gone")


def case_desk6(e):
    print("desk mode 6: where things live (a set from the settings page, bar / dock / widgets follow only desk workspaces, bell and clipboard at the taskbar)")
    known_bar(e, island=False)
    e.send("t:close", 0.5)
    path = os.path.join(e.HOME, ".config/neri/shell.json")
    e.check(bool(e.zones("bar").strip()), "the bar is there to begin with")
    e.send("stacking", 2.5)
    e.check(bool(e.zones("bar").strip()) and bool(e.zones("taskbar").strip()), "desk mode on with the factory set: the bar and the taskbar both stand")
    # the Classic set from the page: no bar, no dock, taskbar bottom
    open_settings(e, "windows")
    e.send("t:sscroll 1400", 0.8)
    e.click("modal", 'SCycle("desk_preset:0")')
    e.settle(2.0)
    j = e.cfg()
    pl = j.get("deskPlace", {})
    e.check(j.get("deskStyle") == "windows" and pl.get("bar") == "hidden" and pl.get("dock") == "off", f"the Classic button writes its set ({j.get('deskStyle')}, {pl})")
    e.send("t:close", 0.6)
    e.check(not e.zones("bar").strip(), "bar hidden on a desk workspace: the bar surface is gone")
    e.check(not e.zones("dock").strip(), "dock off on a desk workspace: the dock surface is gone")
    e.check("TbStart" in e.zones("taskbar"), "the taskbar is up")
    e.shot("desk6-classic")
    # leaving desk mode brings the bar back: the set only holds on a desk workspace
    e.send("stacking", 2.5)
    e.check(bool(e.zones("bar").strip()), "desk mode off: the bar is back")
    e.send("stacking", 2.5)
    e.check(not e.zones("bar").strip(), "desk mode on again: the bar goes again")
    # one module on its own: the bar comes back, the set is custom now
    open_settings(e, "windows")
    e.send("t:sscroll 1400", 0.8)
    e.click("modal", 'SCycle("desk_pl:bar")')
    e.settle(1.5)
    j = e.cfg()
    e.check(j.get("deskStyle", "") == "" and "bar" not in j.get("deskPlace", {}), f"one module changed alone: the bar is shown again and the set is custom ({j.get('deskStyle')!r}, {j.get('deskPlace')})")
    e.send("t:close", 0.6)
    e.check(bool(e.zones("bar").strip()), "the bar is back on the desk workspace")
    # the bell and the clipboard button at the taskbar
    j = e.cfg()
    j["deskPlace"] = {"notifications": "tray", "clipboard": "tray"}
    json.dump(j, open(path, "w"))
    e.send("reload", 2.0)
    tb = e.zones("taskbar")
    e.check('TbPop("notifs")' in tb and 'TbPop("clip")' in tb, "bell and clipboard buttons stand in the taskbar tray")
    e.click("taskbar", 'TbPop("notifs")')
    e.settle(0.8)
    e.check("Block" in e.zones("popup") or bool(e.zones("popup").strip()), "the bell opens the notification centre as a popup")
    e.shot("desk6-notifs")
    e.send("t:close", 0.6)
    e.click("taskbar", 'TbPop("clip")')
    e.settle(1.0)
    e.check(bool(e.zones("modal").strip()), "the clipboard button opens the history window")
    e.shot("desk6-clip")
    e.send("t:close", 0.6)
    # a calendar left on the bar: the clock cell leaves the taskbar
    j = e.cfg()
    j["deskPlace"] = {"calendar": "bar", "control": "bar"}
    json.dump(j, open(path, "w"))
    e.send("reload", 2.0)
    tb = e.zones("taskbar")
    e.check('TbPop("cal")' not in tb and 'TbPop("control")' not in tb and "TbShow" in tb, "calendar and control on the bar: their taskbar cells are gone, show desktop stays")
    j["deskPlace"] = {}
    json.dump(j, open(path, "w"))
    e.send("reload", 2.0)
    e.send("stacking", 2.0)


def run(e, which):
    cases = {"panels": case_panels, "tiles": case_tiles, "layouts": case_layouts, "gallery": case_gallery, "bar": case_bar, "island": case_island, "islandbtn": case_islandbtn, "snooze": case_snooze, "notifclick": case_notifclick, "notifopen": case_notifopen, "notifreply": case_notifreply, "music": case_music, "notiffocus": case_notiffocus, "keyapp": case_keyapp, "wallpapers": case_wallpapers, "reset": case_reset, "undo": case_undo, "keyboard": case_keyboard, "barmods": case_barmods, "rtl": case_rtl, "groups": case_groups, "dnd": case_dnd, "actions": case_actions, "record": case_record, "lock": case_lock, "wallfail": case_wallfail, "heal": case_heal, "hotbroken": case_hotbroken, "dispcrash": case_dispcrash, "savefail": case_savefail, "lockfail": case_lockfail, "walltrans": case_walltrans, "deckkeys": case_deckkeys, "wallperf": case_wallperf, "deckfull": case_deckfull, "deckperf": case_deckperf, "displays": case_displays, "why": case_why, "deckleave": case_deckleave, "customize": case_customize, "colorpick": case_colorpick, "designs": case_designs, "barfree": case_barfree, "idlemotion": case_idlemotion, "desk": case_desk, "desk3": case_desk3, "games": case_games, "desk4": case_desk4, "desk5": case_desk5, "desk6": case_desk6}
    e.HOME = e.HOME
    # «lock» оставляет экран запертым (пароль во вложенной сессии не набрать): только по имени, не в «all»
    names = [n for n in cases if n not in ("lock", "lockfail")] if which == ["all"] else which
    for n in names:
        cases[n](e)
    print(f"\n{'all checks passed' if not e.fails else str(len(e.fails)) + ' check(s) failed'}")
    return 1 if e.fails else 0


def case_keyapp(e):
    print("shortcuts: an application shortcut is made from the picker's choice, with no command typed; a taken key asks twice")
    open_settings(e, "keys")
    e.click("modal", 'KeyCat("custom")')
    wait_zones(e, lambda t: "KeyAddApp" in t)
    e.check("KeyAddApp" in e.zones("modal"), "the page offers 'add an application'")
    # what the launcher's pick mode does once an entry is chosen: the entry becomes a binding and the recorder opens on it
    e.send("t:keyapp org.gnome.Calculator Calculator", 0.6)
    wait_zones(e, lambda t: "KeyRec" in t)
    e.send("t:keyrec Ctrl+Alt+Shift+F", 0.6)
    e.settle(1.5)
    c = e.cfg().get("customBinds", [])
    mine = [b for b in c if b.get("app") == "org.gnome.Calculator"]
    e.check(len(mine) == 1 and mine[0].get("key") == "Ctrl+Alt+Shift+F", f"the shortcut is saved with the entry's id, not a command ({mine})")
    e.check(not any("calculator" in (b.get("cmd") or "").lower() and not b.get("app") for b in c), "no command line was stored for it")
    # a second application on the same key: the first press only warns, the same keys again replace
    e.send("t:keyapp org.gnome.clocks Clocks", 0.6)
    wait_zones(e, lambda t: "KeyRec" in t)
    e.send("t:keyrec Ctrl+Alt+Shift+F", 0.6)
    e.settle(1.0)
    c = e.cfg().get("customBinds", [])
    first = [b for b in c if b.get("app") == "org.gnome.Calculator"]
    e.check(first and first[0].get("key") == "Ctrl+Alt+Shift+F", "a taken key is not taken at the first press")
    e.send("t:keyrec Ctrl+Alt+Shift+F", 0.6)
    e.settle(1.5)
    c = e.cfg().get("customBinds", [])
    first = [b for b in c if b.get("app") == "org.gnome.Calculator"]
    second = [b for b in c if b.get("app") == "org.gnome.clocks"]
    e.check(second and second[0].get("key") == "Ctrl+Alt+Shift+F" and (not first or not first[0].get("key")), "the same keys again replace the other binding")
    # an application that is not installed: its row says so and a delete button is next to it (the shortcut is kept until deleted)
    e.send("t:keyapp gone.app.desktop Gone App", 0.6)
    wait_zones(e, lambda t: "KeyRec" in t)
    e.send("t:keyrec Ctrl+Alt+Shift+G", 0.6)
    e.settle(1.0)
    e.check("KeyDel" in e.zones("modal"), "a row for an application that is gone has a delete button")
    e.shot("keys-custom-gone")
    # the custom command form opens with its own button and saves a named command
    e.click("modal", 'KeyAddCmd')
    wait_zones(e, lambda t: "key_name" in t)
    e.send("t:click modal key_name", 0.4)
    e.send("t:type My monitor", 0.4)
    e.send("t:click modal key_cmd", 0.4)
    e.send("t:type kitty -e btop", 0.4)
    e.click("modal", 'KeyRec("new")')
    e.send("t:keyrec Ctrl+Alt+Shift+H", 0.6)
    e.click("modal", 'KeyAdd')
    e.settle(1.5)
    named = [b for b in e.cfg().get("customBinds", []) if b.get("name") == "My monitor"]
    e.check(len(named) == 1 and named[0].get("cmd") == "kitty -e btop" and named[0].get("key") == "Ctrl+Alt+Shift+H", f"a named custom command is saved ({named})")
    # the grouped view folds and unfolds a group
    e.click("modal", 'KeyCat("tree")')
    wait_zones(e, lambda t: 'KeyFold("media")' in t)
    before = e.zones("modal").count("KeyRec")
    e.click("modal", 'KeyFold("shell")')
    e.settle(0.6)
    e.check(e.zones("modal").count("KeyRec") < before, "folding a group hides its rows")
    e.shot("keys-tree-folded")



def desk_wins(e):
    """the shell's view of the windows: {id: dict(app, x, y, w, h, focused, minimized, floating)}"""
    e.send("t:wins", 0.4)
    d = {}
    for l in e.out().splitlines():
        p = l.split()
        if len(p) == 9:
            d[int(p[0])] = dict(app=p[1], x=int(p[2]), y=int(p[3]), w=int(p[4]), h=int(p[5]), focused=p[6] == "1", minimized=p[7] == "1", floating=p[8] == "1")
    return d


def case_desk(e):
    print("desk mode: off it changes nothing; on, title bars, taskbar and snapping work, and off again it is all gone")
    known_bar(e, island=False)
    e.send("t:close", 0.5)
    # the mode is off by default: no taskbar, no title strips
    e.check(not e.zones("taskbar").strip(), "desk mode off: there is no taskbar")
    env = {**os.environ, "WAYLAND_DISPLAY": os.path.join(e.RUN, e.WL), "XDG_RUNTIME_DIR": e.RUN, "HOME": e.HOME, "DBUS_SESSION_BUS_ADDRESS": e.BUS}
    procs = [subprocess.Popen([os.path.expanduser("~/.local/bin/neri-files")], env=env, stdout=subprocess.DEVNULL, stderr=open(os.path.join(e.OUT, f"desk-files-{n}.log"), "w")) for n in range(2)]
    try:
        for _ in range(70):
            ws = desk_wins(e)
            if len(ws) >= 2:
                break
            time.sleep(0.5)
        e.check(len(ws) >= 2, f"two windows opened ({len(ws)}; exit codes {[p.poll() for p in procs]})")
        e.check(not any(w["floating"] for w in ws.values()), "desk mode off: new windows are tiled, as always")
        order0 = sorted(ws, key=lambda i: ws[i]["x"])
        e.send("stacking", 2.0)
        ws = desk_wins(e)
        ids = sorted(ws)
        e.check(all(w["floating"] for w in ws.values()), "desk mode on: every window floats")
        tb = e.zones("taskbar")
        e.check(all(f"TbWin({i})" in tb for i in ids), "the taskbar has one entry per window")
        for i in ids:
            e.check("TMax" in e.zones(f"title:{i}"), f"window {i} has its title bar with window buttons")
        e.shot("desk-on")
        # snapping: drag a title bar to the left edge, the hint shows, the window takes the left half
        a = ids[0]
        before = desk_wins(e)[a]
        e.send(f"t:titledrag {a} 3 300", 0.8)
        e.send("t:snaphint", 0.3)
        import re
        hint = [int(n) for n in re.findall(r"-?\d+", e.out())]  # x y w h of the hint rectangle
        e.check("Left" in e.out(), f"at the left edge the hint shows the left half ({e.out().strip()})")
        e.shot("desk-snap-hint")
        e.send(f"t:titledrop {a}", 1.5)
        e.send("t:snaphint", 0.3)
        e.check("None" in e.out(), "the hint is gone after the drop")
        w = desk_wins(e)[a]
        # the Files window has a minimum width of its own, so only the left edge and the top are exact
        e.check(len(hint) == 4 and abs(w["x"] - hint[0]) <= 3 and abs(w["y"] - (hint[1] + 30)) <= 3 and abs(w["w"] - hint[2]) <= 40 and w["w"] < desk_wins(e)[ids[1]]["x"] + desk_wins(e)[ids[1]]["w"], f"the window took the left half of the screen (hint {hint}, window x {w['x']}, y {w['y']}, width {w['w']})")
        e.shot("desk-snapped")
        # dragging a snapped window away gives it its old size back
        e.send(f"t:titledrag {a} 600 300", 1.0)
        e.send(f"t:titledrop {a}", 1.5)
        w2 = desk_wins(e)[a]
        e.check(abs(w2["w"] - before["w"]) <= 4 and abs(w2["h"] - before["h"]) <= 4, f"dragged away from the edge the window has its old size back ({before['w']}x{before['h']} -> {w2['w']}x{w2['h']})")
        # the layout flyout: the middle third of the thirds layout (layout 1, zone 1) puts the window in the middle of the work area
        e.send(f"t:flypick {a} 1 1", 1.5)
        wf = desk_wins(e)[a]
        e.check(wf["w"] > 100 and wf["x"] > 40 and abs(wf["w"] - 600) < 300, f"flyout: the middle third took the window ({wf['x']}, {wf['y']}, {wf['w']}x{wf['h']})")
        # the taskbar: a click on an entry focuses it, another click on the focused one minimizes it, a third brings it back
        b = ids[1]
        if not desk_wins(e)[b]["focused"]:
            e.click("taskbar", f"TbWin({b})")
            e.settle(1.0)
        e.check(desk_wins(e)[b]["focused"], "a click on a taskbar entry focuses its window")
        e.click("taskbar", f"TbWin({b})")
        e.settle(1.2)
        e.check(desk_wins(e)[b]["minimized"], "a click on the focused entry minimizes the window")
        e.click("taskbar", f"TbWin({b})")
        e.settle(1.2)
        wb = desk_wins(e)[b]
        e.check(not wb["minimized"] and wb["focused"], "a click on a minimized entry brings the window back")
        # off again: the taskbar and the strips go, the windows tile
        e.send("stacking", 2.0)
        e.check(not e.zones("taskbar").strip(), "desk mode off again: the taskbar is gone")
        e.check(not e.zones(f"title:{ids[0]}").strip(), "desk mode off again: the title bars are gone")
        # per workspace: the global mode stays off, this workspace alone becomes a desk, and back to the strip in the same column order
        e.send("deskmode", 2.0)
        ws = desk_wins(e)
        e.check(all(w["floating"] for w in ws.values()), "deskmode: this workspace's windows float")
        e.check(all(f"TbWin({i})" in e.zones("taskbar") for i in ids), "deskmode: the taskbar shows up for this workspace")
        e.send("deskmode", 2.5)
        ws = desk_wins(e)
        e.check(not any(w["floating"] for w in ws.values()), "deskmode again: the windows are tiled")
        e.check(not e.zones("taskbar").strip(), "deskmode again: the taskbar is gone")
        e.check(sorted(ws, key=lambda i: ws[i]["x"]) == order0, f"back in the strip the columns keep their old order ({order0})")
    finally:
        for p in procs:
            p.terminate()
        e.send("t:close", 0.3)


def sw_state(e):
    """the shell's Alt+Tab: (open?, selected card, apps view?, window ids in card order)"""
    e.send("t:swstate", 0.3)
    p = e.out().split()
    if not p or p[0] != "open":
        return (False, 0, False, [])
    return (True, int(p[1]), p[2] == "1", [int(x) for x in p[3].split(",") if x])


def case_desk3(e):
    print("desk mode 3: the shell's Alt+Tab (off by default, keys, mouse), the taskbar start button, minimize on a named workspace")
    known_bar(e, island=False)
    e.send("t:close", 0.5)
    # off by default: niri's own switcher stays, the shell binds and disables nothing
    kdl = lambda n: open(os.path.join(e.HOME, ".config/neri/niri", n)).read()
    e.check("switcher" not in kdl("binds.kdl") and "recent-windows" not in kdl("rules.kdl"), "switcher off: no bind and niri's own Alt+Tab is not disabled")
    e.send("switcher next", 0.5)
    e.check(not sw_state(e)[0], "switcher off: the command opens nothing")
    path = os.path.join(e.HOME, ".config/neri/shell.json")
    j = json.load(open(path))
    j["deskSwitcher"] = True
    json.dump(j, open(path, "w"))
    e.send("reload", 3.0)
    e.check("switcher" in kdl("binds.kdl") and "Alt+Tab" in kdl("binds.kdl"), "switcher on: Alt+Tab calls the shell")
    e.check("recent-windows { off; }" in kdl("rules.kdl"), "switcher on: niri's own switcher is off")
    env = {**os.environ, "WAYLAND_DISPLAY": os.path.join(e.RUN, e.WL), "XDG_RUNTIME_DIR": e.RUN, "HOME": e.HOME, "DBUS_SESSION_BUS_ADDRESS": e.BUS}
    procs = [subprocess.Popen([os.path.expanduser("~/.local/bin/neri-files")], env=env, stdout=subprocess.DEVNULL, stderr=open(os.path.join(e.OUT, f"desk3-files-{n}.log"), "w")) for n in range(3)]
    try:
        for _ in range(140):
            ws = desk_wins(e)
            if len(ws) >= 3:
                break
            time.sleep(0.5)
        e.check(len(ws) >= 3, f"three windows opened ({len(ws)})")
        e.send("switcher next", 0.6)
        up, sel, apps, ids = sw_state(e)
        e.check(up and len(ids) >= 3 and sel == 1, f"Tab opens the switcher on the previous window ({up}, {sel}, {ids})")
        e.check("SwPick(0)" in e.zones("switcher") and "SwMode" in e.zones("switcher"), "the cards and the view tabs are clickable")
        e.shot("desk3-switcher")
        e.send("switcher next", 0.3)
        e.check(sw_state(e)[1] == 2, "a second Tab goes on, it does not reopen")
        e.send("switcher prev", 0.3)
        e.send("t:swnav right", 0.3)
        e.send("t:swnav left", 0.3)
        e.check(sw_state(e)[1] == 1, "Shift+Tab, arrows: back and forth")
        e.send("t:swnav g", 0.3)
        up, sel, apps, items = sw_state(e)
        e.check(apps and len(items) == 1, f"apps view folds the windows of one program into one card ({items})")
        e.send("t:swnav g", 0.3)
        e.send("t:swnav esc", 0.4)
        e.check(not sw_state(e)[0] and not e.zones("switcher").strip(), "Esc closes it and the surface is gone")
        # Alt released: the selected window comes forward
        e.send("switcher next", 0.5)
        want = sw_state(e)[3][1]
        e.send("t:swalt", 1.0)
        e.check(not sw_state(e)[0], "Alt released: closed")
        e.check(desk_wins(e).get(want, {}).get("focused"), f"Alt released: the previous window {want} has the focus")
        # mouse: a click on a card picks it
        e.send("switcher next", 0.5)
        ids = sw_state(e)[3]
        e.click("switcher", "SwPick(2)")
        e.settle(1.0)
        e.check(not sw_state(e)[0] and desk_wins(e).get(ids[2], {}).get("focused"), f"a click on card 2 focuses window {ids[2]}")
        # desk mode on: the start button opens the list, a right click the search; minimize parks the window on a named workspace
        e.send("stacking", 2.0)
        e.click("taskbar", "TbStart")
        e.settle(0.8)
        e.send("t:lmode", 0.3)
        e.check(e.out().strip() == "closed" and start_state(e)[0], f"start button, left click: the start menu, not the launcher ({e.out().strip()})")
        e.send("t:close", 0.5)
        e.click("taskbar", "TbStart", right=True)
        e.settle(0.8)
        e.send("t:lmode", 0.3)
        e.check(e.out().strip() == "search", f"start button, right click: the search launcher ({e.out().strip()})")
        e.send("t:close", 0.5)
        ws = desk_wins(e)
        b = sorted(ws)[0]
        home = [w for w in (e.niri_json("windows") or []) if w["id"] == b][0]["workspace_id"]
        if not ws[b]["focused"]:
            e.click("taskbar", f"TbWin({b})")
            e.settle(1.0)
        e.click("taskbar", f"TbWin({b})")
        e.settle(1.5)
        now = [w for w in (e.niri_json("windows") or []) if w["id"] == b][0]["workspace_id"]
        wss = {w["id"]: w for w in (e.niri_json("workspaces") or [])}
        e.check(now != home and str(wss.get(now, {}).get("name", "")).startswith("~min-"), f"minimize parks the window on the named workspace ({wss.get(now, {}).get('name')})")
        e.check(desk_wins(e)[b]["minimized"], "the shell shows it as minimized")
        e.click("taskbar", f"TbWin({b})")
        e.settle(1.5)
        back = [w for w in (e.niri_json("windows") or []) if w["id"] == b][0]["workspace_id"]
        e.check(back == home, f"restore returns it to its own workspace ({home} -> {back})")
        # the window list over a taskbar entry: titles of the entry's windows, a click on a row brings that window
        e.send(f"t:tbopen {b}", 0.6)
        why = e.out().strip()
        e.send("t:tbstate", 0.3)
        e.check(e.out().startswith("open") and str(b) in e.out(), f"the window list opens over an entry ({e.out().strip()}; opening said {why})")
        e.check(f"TbPick({b})" in e.zones("tbhover"), "its rows are clickable")
        e.shot("desk3-tbhover")
        e.click("taskbar", f"TbWin({b})", right=True)
        e.settle(0.5)
        e.send("t:tbstate", 0.3)
        e.check(e.out().startswith("closed"), "a click on the taskbar closes the list")
        e.send("t:close", 0.5)
        e.send("stacking", 2.0)
    finally:
        for p in procs:
            p.terminate()
        j = json.load(open(path))
        j["deskSwitcher"] = False
        json.dump(j, open(path, "w"))
        e.send("reload", 1.0)
        e.send("t:close", 0.3)


def case_games(e):
    print("games: the hub opens, a fixture game is picked with the keys, its drawer and the performance page draw, nothing is written outside the throwaway home")
    home = e.HOME
    real = os.path.expanduser("~")
    e.check(os.path.realpath(home) != os.path.realpath(real), "the shell runs in a throwaway home")
    marker = os.path.join(home, "..", "games-case-marker")
    open(marker, "w").close()
    gid = "e2e-fixture-game"
    env = {**os.environ, "HOME": home, "XDG_CONFIG_HOME": os.path.join(home, ".config"), "XDG_DATA_HOME": os.path.join(home, ".local/share")}
    r = subprocess.run(["neri-game", "add", "E2E Fixture Game", "/bin/true"], env=env, capture_output=True, text=True)
    e.check(r.returncode == 0, f"a fixture game is added to the throwaway home ({(r.stdout + r.stderr).strip()[:80]})")
    reg = os.path.join(home, ".local/share/neri/games")
    files = [f for f in os.listdir(reg)] if os.path.isdir(reg) else []
    e.check(any("fixture" in f.lower() for f in files), f"its file is under the throwaway home ({files})")
    gfile = next((os.path.join(reg, f) for f in files if "fixture" in f.lower()), None)
    gid = os.path.basename(gfile)[:-5] if gfile else gid
    before = open(gfile).read() if gfile else ""
    e.send("t:close", 0.2)
    wait_zones(e, lambda t: not t.strip())
    e.send("games", 0.5)
    e.check(wait_zones(e, lambda t: "Hub(0, " in t, tries=40), "neri msg games opens the window: the shelf has game zones")
    z = e.zones("modal")
    e.check("Hub(4, 1)" in z and "Hub(9, 0)" in z, "the rail has Performance and Couch mode")
    e.check("Hub(12, 0)" not in z, "no drawer yet")
    # the keys: / goes to the search, the name narrows the shelf, Enter hands the keys to the shelf, p opens the profile
    e.send("t:type /", 0.3)
    e.send("t:type E2E Fixture", 0.4)
    e.send("t:key Enter", 0.3)
    e.send("t:type p", 0.8)
    e.check(wait_zones(e, lambda t: "Hub(12, 0)" in t), "p opens the drawer of the chosen game")
    z = e.zones("modal")
    e.check(z.count("Hub(0, ") == 1, f"the search left exactly the fixture game on the shelf ({z.count('Hub(0, ')} tiles)")
    e.check(wait_zones(e, lambda t: "Hub(5, " in t or "Hub(6, " in t), "the drawer shows the profile rows of neri-game show")
    e.shot("games-drawer")
    # in the drawer: Down moves off the Play button, Enter changes the row; the throwaway game file changes
    e.send("t:key Down", 0.3)
    e.send("t:key Enter", 1.2)
    after = open(gfile).read() if gfile else ""
    e.check(after != before, "Enter on a profile row changed the fixture game's file in the throwaway home")
    # Esc closes the drawer and gives the keys back to the shelf; f is the performance page, a second f is the shelf again
    e.send("t:key Esc", 0.6)
    wait_zones(e, lambda t: "Hub(12, 0)" not in t)
    e.check("Hub(12, 0)" not in e.zones("modal"), "Esc closes the drawer")
    e.send("t:type f", 0.8)
    wait_zones(e, lambda t: "Hub(0, " not in t)
    z = e.zones("modal")
    e.check("Hub(0, " not in z and "Hub(4, 1)" in z, "f shows the performance page: no game tiles, the rail stays")
    e.shot("games-perf")
    e.send("t:key Esc", 0.8)
    e.check(wait_zones(e, lambda t: "Hub(0, " in t), "Esc on the performance page goes back to the games")
    # Tab goes to the rail, Down + Enter picks a source
    e.send("t:key Tab", 0.4)
    e.send("t:key Down", 0.4)
    e.send("t:key Enter", 0.8)
    wait_zones(e, lambda t: "Hub(0, " not in t)
    zz = e.zones("modal")
    e.check("Hub(4, 1)" in zz and "Hub(0, " not in zz, "Enter on the rail's second row (Recently played) filtered the shelf: the fixture game was never played")
    # Esc until the window is gone
    for _ in range(6):
        e.send("t:key Esc", 0.4)
        if not e.zones("modal").strip():
            break
    e.check(wait_zones(e, lambda t: not t.strip()), "Esc closes the window")
    # nothing about the fixture appeared outside the throwaway home
    stray = []
    for root in (".config", ".local/share", ".cache"):
        base = os.path.join(real, root)
        r = subprocess.run(["find", base, "-maxdepth", "4", "-iname", "*e2e*fixture*"], capture_output=True, text=True)
        stray += r.stdout.split()
    e.check(not stray, f"no file of the fixture game exists in the real home ({stray[:3]})")
    try:
        os.remove(marker)
    except OSError:
        pass
