import { formatLocalClockTime } from "./editorInsert";

export type LocationInsertFormat = "openstreetmap" | "coordinates" | "geo";

export const LOCATION_INSERT_FORMAT_KEY = "grafium.editor.locationFormat";
export const DEFAULT_LOCATION_INSERT_FORMAT: LocationInsertFormat = "openstreetmap";

export interface Position {
  timestamp: number;
  coords: {
    latitude: number;
    longitude: number;
    accuracy: number | null;
    altitude: number | null;
    altitudeAccuracy: number | null;
    speed: number | null;
    heading: number | null;
  };
}

export interface PositionOptions {
  enableHighAccuracy: boolean;
  timeout: number;
  maximumAge: number;
}

interface PermissionStatus {
  location: string;
  coarseLocation: string;
}

export interface LocationProvider {
  checkPermissions: () => Promise<PermissionStatus>;
  requestPermissions: (permissions: ["location"]) => Promise<PermissionStatus>;
  getCurrentPosition: (options?: PositionOptions) => Promise<Position>;
}

interface AndroidLocationBridge {
  getCurrentPosition: (
    requestId: string,
    enableHighAccuracy: boolean,
    timeout: number,
    maximumAge: number,
  ) => void;
}

interface AndroidLocationWindow extends Window {
  GrafiumLocationBridge?: AndroidLocationBridge;
  __GRAFIUM_LOCATION_CALLBACKS?: Record<string, (payload: string) => void>;
}

export function isLocationInsertFormat(value: string | null): value is LocationInsertFormat {
  return value === "openstreetmap" || value === "coordinates" || value === "geo";
}

export function readLocationInsertFormat(storage?: Pick<Storage, "getItem"> | null): LocationInsertFormat {
  const source = storage ?? (typeof localStorage === "undefined" ? null : localStorage);
  if (!source) return DEFAULT_LOCATION_INSERT_FORMAT;
  try {
    const saved = source.getItem(LOCATION_INSERT_FORMAT_KEY);
    return isLocationInsertFormat(saved) ? saved : DEFAULT_LOCATION_INSERT_FORMAT;
  } catch {
    return DEFAULT_LOCATION_INSERT_FORMAT;
  }
}

export function saveLocationInsertFormat(
  format: LocationInsertFormat,
  storage?: Pick<Storage, "setItem"> | null,
): void {
  const target = storage ?? (typeof localStorage === "undefined" ? null : localStorage);
  if (!target) return;
  try {
    target.setItem(LOCATION_INSERT_FORMAT_KEY, format);
  } catch {
    // Keep the selected in-memory setting usable when storage is unavailable.
  }
}

function fixedCoordinates(position: Position): { latitude: string; longitude: string } {
  return {
    latitude: position.coords.latitude.toFixed(6),
    longitude: position.coords.longitude.toFixed(6),
  };
}

export function formatLocation(position: Position, format: LocationInsertFormat): string {
  const { latitude, longitude } = fixedCoordinates(position);
  const label = `${latitude}, ${longitude}`;
  if (format === "coordinates") return `Location: ${label}`;
  if (format === "geo") return `[Location: ${label}](geo:${latitude},${longitude})`;
  const url = `https://www.openstreetmap.org/?mlat=${latitude}&mlon=${longitude}#map=18/${latitude}/${longitude}`;
  return `[Location: ${label}](${url})`;
}

export function timeAndLocationSnippet(
  position: Position,
  format = readLocationInsertFormat(),
  date = new Date(),
): string {
  return `${formatLocalClockTime(date)} ${formatLocation(position, format)}\n`;
}

function permissionGranted(status: PermissionStatus): boolean {
  return status.location === "granted" || status.coarseLocation === "granted";
}

function permissionCanPrompt(status: PermissionStatus): boolean {
  return [status.location, status.coarseLocation].some(
    (state) => state === "prompt" || state === "prompt-with-rationale",
  );
}

export async function requestCurrentPosition(
  provider?: LocationProvider,
): Promise<Position> {
  if (!provider) return requestAndroidPosition();
  let permissions = await provider.checkPermissions();
  if (!permissionGranted(permissions) && permissionCanPrompt(permissions)) {
    permissions = await provider.requestPermissions(["location"]);
  }
  if (!permissionGranted(permissions)) {
    throw new Error("Location permission was not granted.");
  }
  return provider.getCurrentPosition({
    enableHighAccuracy: permissions.location === "granted",
    timeout: 15_000,
    maximumAge: 60_000,
  });
}

async function requestAndroidPosition(): Promise<Position> {
  if (typeof window === "undefined") {
    throw new Error("Location insertion is unavailable on this platform.");
  }
  const androidWindow = window as AndroidLocationWindow;
  const bridge = androidWindow.GrafiumLocationBridge;
  if (!bridge) throw new Error("Location insertion is unavailable on this platform.");

  const requestId =
    `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;
  const callbacks = androidWindow.__GRAFIUM_LOCATION_CALLBACKS ??= {};
  return new Promise<Position>((resolve, reject) => {
    callbacks[requestId] = (payload) => {
      delete callbacks[requestId];
      try {
        const result = JSON.parse(payload) as {
          ok: boolean;
          position?: Position;
          error?: string;
        };
        if (result.ok && result.position) {
          resolve(result.position);
        } else {
          reject(new Error(result.error || "Android location request failed."));
        }
      } catch {
        reject(new Error("Android returned an invalid location result."));
      }
    };
    try {
      bridge.getCurrentPosition(requestId, true, 15_000, 60_000);
    } catch (error) {
      delete callbacks[requestId];
      reject(error);
    }
  });
}
