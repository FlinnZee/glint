<script lang="ts" module>
  // 24 px grid, 1.7 px round strokes. Drawn for this project, so they share one weight.
  const glyphs = {
    grid: "M5.5 5.5h.01M12 5.5h.01M18.5 5.5h.01M5.5 12h.01M12 12h.01M18.5 12h.01M5.5 18.5h.01M12 18.5h.01M18.5 18.5h.01",
    search: "M10.8 17.3a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13zM15.6 15.6 20 20",
    wifi: "M2.8 9.2a13.5 13.5 0 0 1 18.4 0M6 12.7a8.8 8.8 0 0 1 12 0M9.1 16.1a4.3 4.3 0 0 1 5.8 0M12 19.4h.01",
    wired: "M4 5.5h16v9.5H4zM9 19h6M12 15v4",
    offline: "M2.8 9.2a13.5 13.5 0 0 1 4-2.7M10.7 4.6a13.5 13.5 0 0 1 10.5 4.6M6 12.7a8.8 8.8 0 0 1 3.9-2.2M14.9 11a8.8 8.8 0 0 1 3.1 1.7M9.1 16.1a4.3 4.3 0 0 1 5.8 0M12 19.4h.01M4 3l16 18",
    volume: "M4 9.6v4.8h3.2L11.5 18V6L7.2 9.6H4zM15 9.3a3.8 3.8 0 0 1 0 5.4M17.6 6.6a7.6 7.6 0 0 1 0 10.8",
    "volume-low": "M4 9.6v4.8h3.2L11.5 18V6L7.2 9.6H4zM15 9.3a3.8 3.8 0 0 1 0 5.4",
    mute: "M4 9.6v4.8h3.2L11.5 18V6L7.2 9.6H4zM15.5 9.5l5 5M20.5 9.5l-5 5",
    bluetooth: "M7 7.5l10 9-5 4.5V3l5 4.5-10 9",
    sun: "M12 15.8a3.8 3.8 0 1 0 0-7.6 3.8 3.8 0 0 0 0 7.6zM12 2.8v2M12 19.2v2M2.8 12h2M19.2 12h2M5.5 5.5l1.4 1.4M17.1 17.1l1.4 1.4M5.5 18.5l1.4-1.4M17.1 6.9l1.4-1.4",
    moon: "M19.5 14.2A8 8 0 0 1 9.8 4.5a8 8 0 1 0 9.7 9.7z",
    play: "M7.5 5.2v13.6L18.5 12 7.5 5.2z",
    pause: "M8.2 5.5v13M15.8 5.5v13",
    next: "M5.5 5.8v12.4L15 12 5.5 5.8zM18.5 6v12",
    previous: "M18.5 5.8v12.4L9 12l9.5-6.2zM5.5 6v12",
    sliders: "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.8v4.4M9 14.8v4.4",
    power: "M12 3.5v8M6.6 6.8a7.5 7.5 0 1 0 10.8 0",
    lock: "M6 10.5h12v9.5H6zM8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5",
    restart: "M19.5 12a7.5 7.5 0 1 1-2.4-5.5M19.5 4v4h-4",
    signout: "M10 4.5H5v15h5M14.5 8l4 4-4 4M18.5 12H9.5",
    close: "M6 6l12 12M18 6 6 18",
    minus: "M5.5 12h13",
    plus: "M12 5.5v13M5.5 12h13",
    check: "M5 12.5l4.5 4.5L19 7.5",
    pin: "M9.5 3.5h5l-.8 6 3.3 3.5H7l3.3-3.5-.8-6zM12 13v7.5",
    unpin: "M9.5 3.5h5l-.8 6 3.3 3.5H7l3.3-3.5-.8-6zM12 13v7.5M4 4l16 16",
    left: "M14.5 6l-6 6 6 6",
    right: "M9.5 6l6 6-6 6",
    up: "M6 14.5l6-6 6 6",
    down: "M6 9.5l6 6 6-6",
    snip: "M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4M9 12h6M12 9v6",
    pulse: "M3 12h4l2.5-6 4 12 2.5-6h5",
    battery: "M3.5 8.5h15v7h-15zM21 11v2",
    bolt: "M13 3 5.5 13.5H12L11 21l7.5-10.5H12L13 3z",
    window: "M4 5.5h16v13H4zM4 9.5h16",
    external: "M13 5h6v6M19 5l-8.5 8.5M17 14v5H5V7h5",
    download: "M12 4.5v10.5M7.5 10.5 12 15l4.5-4.5M5 19.5h14",
    folder: "M3.5 6.5h6l2 2.5h9v9.5h-17z",
    note: "M9 17.5V5.5l10-2v12M9 17.5a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM19 15.5a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z",
    cloud: "M7 18.5h10a4 4 0 0 0 .6-7.95 5.5 5.5 0 0 0-10.7 1.2A3.4 3.4 0 0 0 7 18.5z",
    partly: "M8 3.6v1.4M3.6 5.6l1 1M2.4 10h1.4M5.9 12.2a3.3 3.3 0 0 1 4.6-4.4M10 19.5h7.5a3.5 3.5 0 0 0 .5-6.96 4.8 4.8 0 0 0-9.3 1.06A3 3 0 0 0 10 19.5z",
    rain: "M7 15h10a4 4 0 0 0 .6-7.95 5.5 5.5 0 0 0-10.7 1.2A3.4 3.4 0 0 0 7 15zM8.6 18l-.9 2.4M12.5 18l-.9 2.4M16.4 18l-.9 2.4",
    snow: "M7 15h10a4 4 0 0 0 .6-7.95 5.5 5.5 0 0 0-10.7 1.2A3.4 3.4 0 0 0 7 15zM8 19.4h.01M12 19.4h.01M16 19.4h.01",
    storm: "M7 15h10a4 4 0 0 0 .6-7.95 5.5 5.5 0 0 0-10.7 1.2A3.4 3.4 0 0 0 7 15zM12.8 16.2l-2.3 3h3l-2.3 3",
    fog: "M7 13.5h10a4 4 0 0 0 .6-7.95 5.5 5.5 0 0 0-10.7 1.2A3.4 3.4 0 0 0 7 13.5zM5 17h14M7.5 20.3h9",
    wind: "M3 9h10.4a2.4 2.4 0 1 0-2.3-3.1M3 15h14.4a2.4 2.4 0 1 1-2.3 3.1M3 12h7",
    drop: "M12 3.5c3.2 3.8 5.5 6.6 5.5 9.7a5.5 5.5 0 0 1-11 0c0-3.1 2.3-5.9 5.5-9.7z",
    usb: "M8 9.5h8V19a2 2 0 0 1-2 2h-4a2 2 0 0 1-2-2zM9.5 9.5v-6h5v6M11 6.2h.01M13 6.2h.01",
    eject: "M12 5.2l6.2 7.6H5.8L12 5.2zM5.8 17.5h12.4",
    clipboard: "M8.5 5H6v15.5h12V5h-2.5M8.5 3.5h7v3.2h-7zM9 11.5h6M9 15.5h4",
    hourglass: "M7 3.5h10M7 20.5h10M8 3.5v3c0 2.2 4 3.3 4 5.5s-4 3.3-4 5.5v3M16 3.5v3c0 2.2-4 3.3-4 5.5s4 3.3 4 5.5v3",
    image: "M4 5.5h16v13H4zM4.5 16l4.2-4.2 3.8 3.8 2.7-2.7 4.3 4.3M15.3 9.3h.01",
    trash: "M5 7h14M9.5 7V4.5h5V7M7 7l.8 13h8.4L17 7M10.3 10.5v6M13.7 10.5v6",
    widgets: "M4.5 4.5H11V11H4.5zM13 13h6.5v6.5H13zM4.5 13H11v6.5H4.5zM16.25 4.3v6.9M12.8 7.75h6.9",
    globe: "M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17zM3.5 12h17M12 3.5c2.3 2.4 3.4 5.2 3.4 8.5s-1.1 6.1-3.4 8.5c-2.3-2.4-3.4-5.2-3.4-8.5S9.7 5.9 12 3.5z",
    clock: "M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17zM12 7.5V12l3 2",
    pill: "M7.5 9h9a3 3 0 0 1 0 6h-9a3 3 0 0 1 0-6z",
    bar: "M3 9.5h18v5H3z",
  } as const;

  export type IconName = keyof typeof glyphs;
</script>

<script lang="ts">
  let { name, size = 18, filled = false }: { name: IconName; size?: number; filled?: boolean } = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill={filled ? "currentColor" : "none"}
  stroke="currentColor"
  stroke-width={name === "grid" ? 2.6 : 1.7}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={glyphs[name]} />
</svg>

<style>
  svg {
    display: block;
    flex: none;
  }
</style>
