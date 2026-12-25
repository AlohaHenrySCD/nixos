"""Toggle a floating wiremix audio mixer in Niri and close it on focus loss."""
import json
import subprocess
import threading


def niri(query):
    result = subprocess.run(["niri", "msg", "--json", query], capture_output=True, text=True)
    if result.returncode != 0:
        return None
    try:
        return json.loads(result.stdout)
    except ValueError:
        return None


def close_window(window_id):
    subprocess.run(
        ["niri", "msg", "action", "close-window", "--id", str(window_id)],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )


def main():
    windows = niri("windows") or []
    workspaces = niri("workspaces") or []
    active_ws = next((ws["id"] for ws in workspaces if ws.get("is_focused")), None)
    existing = [w for w in windows if w.get("app_id") == "wiremix-mixer"]
    if existing:
        on_active = any(w.get("workspace_id") == active_ws for w in existing) if active_ws is not None else True
        for window in existing:
            close_window(window["id"])
        if on_active:
            return

    events = subprocess.Popen(
        ["niri", "msg", "--json", "event-stream"],
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        text=True,
    )
    proc = subprocess.Popen(
        ["kitty", "--class", "wiremix-mixer", "--title", "Audio Mixer", "-e", "wiremix", "--tab", "playback"]
    )

    def stop_on_exit():
        proc.wait()
        if events.poll() is None:
            events.terminate()

    threading.Thread(target=stop_on_exit, daemon=True).start()
    mixer_id = None
    mixer_ws = None
    seen_focus = False
    try:
        for line in events.stdout:
            try:
                event = json.loads(line)
            except ValueError:
                continue
            if "WindowOpenedOrChanged" in event:
                window = event["WindowOpenedOrChanged"].get("window") or {}
                if window.get("app_id") == "wiremix-mixer" and (mixer_id is None or window.get("id") == mixer_id):
                    mixer_id = window.get("id")
                    mixer_ws = window.get("workspace_id")
                    if window.get("is_focused"):
                        seen_focus = True
            elif "WindowFocusChanged" in event:
                focused_id = event["WindowFocusChanged"].get("id")
                if mixer_id is not None and focused_id == mixer_id:
                    seen_focus = True
                elif mixer_id is not None and seen_focus and focused_id != mixer_id:
                    close_window(mixer_id)
                    break
            elif "WorkspaceActivated" in event and seen_focus and mixer_id is not None:
                ws = event["WorkspaceActivated"]
                if ws.get("focused") and mixer_ws is not None and ws.get("id") != mixer_ws:
                    close_window(mixer_id)
                    break
            elif "WindowClosed" in event and mixer_id is not None:
                if event["WindowClosed"].get("id") == mixer_id:
                    break
    finally:
        if events.poll() is None:
            events.terminate()
        events.wait()


if __name__ == "__main__":
    main()
