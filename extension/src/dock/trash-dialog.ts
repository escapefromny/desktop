/**
 * Empty Trash's confirmation, worded and laid out as macOS's: a question,
 * a warning, Cancel and Empty Trash (the default). Built from the shell's
 * `ModalDialog` and `Dialog.MessageDialogContent`, the shell's own modal
 * confirmation pieces.
 */

import Clutter from 'gi://Clutter';
import * as Dialog from 'resource:///org/gnome/shell/ui/dialog.js';
import * as ModalDialog from 'resource:///org/gnome/shell/ui/modalDialog.js';

export const EMPTY_TRASH_TITLE = 'Are you sure you want to permanently erase the items in the Trash?';
export const EMPTY_TRASH_DESCRIPTION = 'You can’t undo this action.';
export const CANCEL_LABEL = 'Cancel';
export const EMPTY_TRASH_LABEL = 'Empty Trash';

export interface ConfirmDialog {
    /** Closes the dialog at once (dock teardown) without confirming. */
    destroy(): void;
}

/**
 * Opens the dialog. `confirm` runs when Empty Trash is chosen; `closed`
 * runs once whenever the dialog goes, however it goes. Null when it could
 * not be opened (no modal grab): it is gone already, and `closed` has run.
 */
export function confirmEmptyTrash(confirm: () => void, closed: () => void): ConfirmDialog | null {
    const dialog = new ModalDialog.ModalDialog({destroyOnClose: true});
    let gone = false;
    dialog.connect('destroy', () => {
        gone = true;
        closed();
    });
    dialog.contentLayout.add_child(new Dialog.MessageDialogContent({
        title: EMPTY_TRASH_TITLE,
        description: EMPTY_TRASH_DESCRIPTION,
    }));
    dialog.setButtons([
        {label: CANCEL_LABEL, action: () => dialog.close(), key: Clutter.KEY_Escape},
        {
            label: EMPTY_TRASH_LABEL,
            action: () => {
                dialog.close();
                confirm();
            },
            default: true,
        },
    ]);
    if (!dialog.open()) {
        dialog.destroy();
        return null;
    }
    return {
        destroy: () => {
            if (gone) return;
            // Drops the modal grab, then the actor (the fade-out would outlive the dock).
            dialog.close();
            if (!gone) dialog.destroy();
        },
    };
}
