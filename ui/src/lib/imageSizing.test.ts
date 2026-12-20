import { describe, expect, it } from "vitest";
import {
  assetPathFromImageUrl,
  formatImageScale,
  localImageFilename,
  formatScaledImageDimensions,
  IMAGE_SIZE_SCALES,
  scaledImageDimensions,
} from "./imageSizing";

describe("image sizing helpers", () => {
  it("includes shrink and enlarge presets in menu order", () => {
    expect(IMAGE_SIZE_SCALES).toEqual([0.25, 0.5, 2, 3, 4, 5, 6, 7, 8]);
    expect(IMAGE_SIZE_SCALES.map(formatImageScale)).toEqual([
      "1/4x",
      "1/2x",
      "2x",
      "3x",
      "4x",
      "5x",
      "6x",
      "7x",
      "8x",
    ]);
  });

  it("formats the scaled image dimensions shown beside menu items", () => {
    expect(formatScaledImageDimensions(0.5, 800, 600)).toBe("400x300px");
    expect(formatScaledImageDimensions(2, 800, 600)).toBe("1600x1200px");
  });

  it("clamps huge scale options to a safe maximum", () => {
    expect(scaledImageDimensions(8, 2000, 1000)).toEqual({ width: 3200, height: 1600 });
  });
});

describe("localImageFilename", () => {
  it("returns the file name of graph images only", () => {
    expect(localImageFilename("../assets/my%20pic.png")).toBe("my pic.png");
    expect(localImageFilename("<assets/a b.png>")).toBe("a b.png");
    expect(localImageFilename("https://x.test/a.png")).toBeNull();
    expect(localImageFilename("data:image/png;base64,AA")).toBeNull();
  });
});

describe("assetPathFromImageUrl", () => {
  it("reads desktop and Android asset URLs", () => {
    expect(assetPathFromImageUrl("grafium-asset://localhost/assets/a%20b.png")).toBe("assets/a b.png");
    expect(assetPathFromImageUrl("http://grafium-asset.localhost/assets/a.png")).toBe("assets/a.png");
    expect(assetPathFromImageUrl("https://example.com/assets/a.png")).toBeNull();
  });
});
