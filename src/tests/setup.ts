import "@testing-library/jest-dom/vitest";

// jsdom lacks ResizeObserver (used by Svelte's bind:clientWidth).
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;
