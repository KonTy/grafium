const NUMBER_RUSH_CONFIRM_KEY = "grafium.games.numberRush.confirm";

/** Whether Number Rush waits for Enter/Check before judging an answer. */
export function isNumberRushConfirmEnabled(): boolean {
  try {
    return typeof localStorage !== "undefined"
      && localStorage.getItem(NUMBER_RUSH_CONFIRM_KEY) === "on";
  } catch {
    return false;
  }
}

export function setNumberRushConfirmEnabled(enabled: boolean): void {
  try {
    if (typeof localStorage !== "undefined") {
      localStorage.setItem(NUMBER_RUSH_CONFIRM_KEY, enabled ? "on" : "off");
    }
  } catch {
    // The preference still applies for the current session.
  }
}
