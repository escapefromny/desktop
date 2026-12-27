import Clutter from 'gi://Clutter';

/**
 * Parse a GTK accelerator string and send it as synthetic key events.
 *
 * A keysym on a shifted level ("<Primary>question", "plus", "Z") needs no
 * Shift here: mutter's virtual keyboard finds the keysym's keycode and
 * level in the current layout and presses the level's modifier itself
 * (Shift_L for level 1, ISO_Level3_Shift for level 2) around the key
 * (mutter 50 src/backends/native/meta-virtual-input-device-native.c,
 * notify_keyval_in_impl -> pick_keycode_for_keyval_in_current_group_in_impl
 * and apply_level_modifiers_in_impl). So "<Primary>question" arrives as
 * Ctrl+Shift+slash on a US layout, and an explicit <Shift> on such a key
 * is harmless: the modifier is released after the key either way.
 */
export function sendAccelerator(accelStr: string): boolean {
    if (!accelStr) return false;

    let mods = 0;
    let remaining = accelStr;

    const modMap: Record<string, number> = {
        '<Primary>': Clutter.ModifierType.CONTROL_MASK,
        '<Control>': Clutter.ModifierType.CONTROL_MASK,
        '<Ctrl>': Clutter.ModifierType.CONTROL_MASK,
        '<Shift>': Clutter.ModifierType.SHIFT_MASK,
        '<Alt>': Clutter.ModifierType.MOD1_MASK,
        '<Super>': Clutter.ModifierType.SUPER_MASK,
        '<Meta>': Clutter.ModifierType.META_MASK,
    };

    for (const [tag, mask] of Object.entries(modMap)) {
        while (remaining.includes(tag)) {
            mods |= mask;
            remaining = remaining.replace(tag, '');
        }
    }

    // remaining is the key name (e.g. 'c', 'Return', 'F2', 'plus')
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const clutterAny = Clutter as any;
    const constName = `KEY_${remaining}`;
    const keyval = clutterAny[constName] as number | undefined;

    if (!keyval) {
        log(`[escapefromny] Unknown key: Clutter.${constName}`);
        return false;
    }

    try {
        // eslint-disable-next-line @typescript-eslint/no-explicit-any
        const backend = Clutter.get_default_backend() as any;
        const seat = backend.get_default_seat();
        const vdev = seat.create_virtual_device(
            Clutter.InputDeviceType.KEYBOARD_DEVICE,
        );
        const time = Clutter.get_current_event_time();

        if (mods & Clutter.ModifierType.CONTROL_MASK)
            vdev.notify_keyval(time, Clutter.KEY_Control_L, Clutter.KeyState.PRESSED);
        if (mods & Clutter.ModifierType.SHIFT_MASK)
            vdev.notify_keyval(time, Clutter.KEY_Shift_L, Clutter.KeyState.PRESSED);
        if (mods & Clutter.ModifierType.MOD1_MASK)
            vdev.notify_keyval(time, Clutter.KEY_Alt_L, Clutter.KeyState.PRESSED);
        if (mods & Clutter.ModifierType.SUPER_MASK)
            vdev.notify_keyval(time, Clutter.KEY_Super_L, Clutter.KeyState.PRESSED);

        vdev.notify_keyval(time, keyval, Clutter.KeyState.PRESSED);
        vdev.notify_keyval(time, keyval, Clutter.KeyState.RELEASED);

        if (mods & Clutter.ModifierType.SUPER_MASK)
            vdev.notify_keyval(time, Clutter.KEY_Super_L, Clutter.KeyState.RELEASED);
        if (mods & Clutter.ModifierType.MOD1_MASK)
            vdev.notify_keyval(time, Clutter.KEY_Alt_L, Clutter.KeyState.RELEASED);
        if (mods & Clutter.ModifierType.SHIFT_MASK)
            vdev.notify_keyval(time, Clutter.KEY_Shift_L, Clutter.KeyState.RELEASED);
        if (mods & Clutter.ModifierType.CONTROL_MASK)
            vdev.notify_keyval(time, Clutter.KEY_Control_L, Clutter.KeyState.RELEASED);

        return true;
    } catch (e) {
        log(`[escapefromny] sendAccelerator failed: ${e}`);
        return false;
    }
}
