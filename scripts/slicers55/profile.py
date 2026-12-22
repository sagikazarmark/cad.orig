"""Seed only local settings in a disposable HOME."""
import json

MACHINE = "Bambu Lab A1 0.4 nozzle"


def seed(home, app, custom=False):
    name, version = {"bambu": ("BambuStudio", "02.09.02.65"),
                     "orca": ("OrcaSlicer", "2.5.4")}[app]
    root = home / ".config" / name
    root.mkdir(parents=True)
    filament = "Bambu PLA Basic @BBL A1"
    settings = {
        "header": f"{name} {version}",
        "app": {"version": version, "language": "en_US", "show_home_page": False,
                "show_daily_tips": False, "sync_system_preset": False,
                "sync_user_preset": False, "backup_switch": False,
                "enable_beta_version_update": False, "use_perspective_camera": False},
        "models": [{"vendor": "BBL", "model": "Bambu Lab A1", "nozzle_diameter": "0.4"}],
        "presets": {"machine": MACHINE, "process": "0.20mm Standard @BBL A1",
                    "filaments": [filament]},
        "filaments": {filament: "true"},
    }
    if custom:
        settings["presets"]["machine"]="PS150"
        folder=root/"user/default/machine"
        folder.mkdir(parents=True)
        (folder/"PS150.json").write_text(json.dumps({
            "name":"PS150","inherits":MACHINE,"printer_settings_id":"PS150",
            "printable_area":["0x0","150x0","150x150","0x150"],
            "version":"02.00.00.00","from":"user"}))
    (root / f"{name}.conf").write_text(json.dumps(settings, indent=2))
