## Documentation request

Could the [controlled `NativeSelect` example](https://github.com/sagikazarmark/dioxus-daisyui-components/blob/bc4656cef841c87b4483c05aa407de0e34aecf64/src/components/native_select/docs/examples/controlled.rs) also show how to clear a preset when the state it represents changes elsewhere? The example currently replaces one choice with another. A view can also stop matching **any** preset.

## Reproduce

Tested with [bc4656c](https://github.com/sagikazarmark/dioxus-daisyui-components/commit/bc4656cef841c87b4483c05aa407de0e34aecf64), Dioxus Web 0.7.10, daisyUI 5.8.3 and Chromium 157.0.8103.78 on Linux.

1. Render a standalone `NativeSelect` with placeholder **View** and options **Front**, **Side**. In `on_change`, copy the pick to a separate view signal. Count changes and commits. Let F2 on a wrapping `div` set the view to **Free** without moving focus.
2. Tab to the select, press ArrowDown then Enter to choose **Front**, press F2, then ArrowDown and Enter again.
3. The view stays **Free**, the select displays **Front**, and both counts stay at one. This is expected native behavior: the second pick keeps the same option.

## Working pattern and acceptance test

Keep `let mut selected = use_signal(|| None::<&'static str>);`, pass `value: ReadSignal::from(selected)` and call `selected.set(next)` in `on_change` alongside applying the preset. When F2 changes the view independently, also call `selected.set(None)`. With the [disabled placeholder](https://github.com/sagikazarmark/dioxus-daisyui-components/blob/bc4656cef841c87b4483c05aa407de0e34aecf64/docs/adr/0032-the-native-select-complements-the-listbox.md), this restored **View** without firing another callback. The second pick restored **Front**, both counts reached two and the same select retained focus after each pick.

Please show this sequence in the Preview and cover it with keyboard input. Clearing after every pick in an effect also allowed repeats, but with `appearance: auto` in Chromium two closed-picker ArrowDown presses then chose Front twice. Clearing on external changes let the second press reach Side. For unconditional repeatable commands, a `Button` or `DropdownMenuItem` is another option. The existing API suffices.
