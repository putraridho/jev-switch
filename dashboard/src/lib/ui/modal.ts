// The one way a modal surface (Dialog, BottomSheet, Drawer) opens and closes, so every one
// keeps the same promises:
//
// - it is a native <dialog> shown with showModal(): focus stays inside, the page behind is
//   inert, and it sits in the top layer above every z-index;
// - `Esc` goes through the app's one order of precedence (escape.ts), not the browser's;
// - focus moves in (to `initial`, else the first `[data-autofocus]`, else the surface) and,
//   when it closes, back to whatever had focus before (UI-11: focus is never lost to body).

import { pushEscape } from "../escape";

/** What `openModal` needs. */
export type ModalOptions = {
  /** Called for Esc and for a click on the scrim. */
  onclose: () => void;
  /** The element to focus first. */
  initial?: HTMLElement | null;
  /** Where focus goes on close, when not back to the opener (asked at close time). */
  returnFocus?: () => HTMLElement | null;
};

function focusTarget(
  dialog: HTMLDialogElement,
  initial: HTMLElement | null | undefined,
): HTMLElement {
  if (initial) return initial;
  const marked = dialog.querySelector("[data-autofocus]");
  return marked instanceof HTMLElement ? marked : dialog;
}

/** Opens `dialog` modally; the returned function closes it and returns focus. */
export function openModal(
  dialog: HTMLDialogElement,
  options: ModalOptions,
): () => void {
  const before =
    document.activeElement instanceof HTMLElement
      ? document.activeElement
      : null;
  if (typeof dialog.showModal === "function") {
    if (!dialog.open) dialog.showModal();
  } else dialog.setAttribute("open", "");
  const cancel = (event: Event): void => {
    event.preventDefault();
  };
  dialog.addEventListener("cancel", cancel);
  focusTarget(dialog, options.initial).focus();
  const pop = pushEscape("dialog", () => {
    options.onclose();
    return true;
  });
  return () => {
    pop();
    dialog.removeEventListener("cancel", cancel);
    if (typeof dialog.close === "function" && dialog.open) dialog.close();
    else dialog.removeAttribute("open");
    const target = options.returnFocus?.() ?? before;
    if (target?.isConnected === true) target.focus();
  };
}
