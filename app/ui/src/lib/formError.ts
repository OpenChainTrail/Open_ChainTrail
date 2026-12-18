// A trace form's error tied to its field (audit A11Y-12): the field is marked invalid and
// described by the message, the folded "Limits and options" opens when the field is in it,
// and the focus goes to the field. Only the error case changes anything.

export interface FieldError<F extends string = string> {
  /** The input in error (its `data-field`); null when no one field is to blame. */
  field: F | null;
  message: string;
}

/** The attributes of an input: invalid and described by the message when it is the field in error. */
export function invalidProps(err: FieldError | null, field: string, errorId: string): { "aria-invalid"?: true; "aria-describedby"?: string } {
  return err?.field === field ? { "aria-invalid": true, "aria-describedby": errorId } : {};
}

/** Opens the folded section that holds the field in error and puts the focus on it. */
export function showFieldError(form: HTMLElement | null, err: FieldError | null): void {
  if (!form || !err?.field) return;
  const input = form.querySelector<HTMLElement>(`[data-field="${err.field}"]`);
  if (!input) return;
  const fold = input.closest("details");
  if (fold && !fold.open) fold.open = true;
  input.focus();
}
