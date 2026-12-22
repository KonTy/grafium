const NUMBER_RUSH_CONFIRM_KEY = "grafium.games.numberRush.confirm";

// Holds the choice for this session when storage rejects the write.
let unsavedConfirm: boolean | null = null;

/** Whether Number Rush waits for Enter/Check before judging an answer. */
export function isNumberRushConfirmEnabled(): boolean {
  if (unsavedConfirm !== null) return unsavedConfirm;
  try {
    return localStorage.getItem(NUMBER_RUSH_CONFIRM_KEY) === "on";
  } catch {
    return false;
  }
}

export function setNumberRushConfirmEnabled(enabled: boolean): void {
  try {
    localStorage.setItem(NUMBER_RUSH_CONFIRM_KEY, enabled ? "on" : "off");
    unsavedConfirm = null;
  } catch {
    unsavedConfirm = enabled;
  }
}
