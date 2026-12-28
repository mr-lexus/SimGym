const paths = {
  rollingStart: "M3 19a10 10 0 1 1 18 0H3zM12 15l5-6M5 11l2 1m5-7v2",
  accAttack: "M3 19 6 6h12m-5-4 5 4-5 4",
  accHold: "M3 19 5 5h14l2 14M8 11h8",
  accRelease: "M3 5h6q1 14 12 14",
  accMicro: "M2 12h20m-4-4v8M6 8v8M12 5v14",
  flag: "M5 22V3m0 1c5-4 9 4 15 0v10c-6 4-10-4-15 0",
  hidden: "M3 3l18 18M10 5C17 4 21 10 22 12l-3 4m-3 2C9 21 4 16 2 12l4-5m3 3a4 4 0 0 0 5 5",
  star: "m12 2.8 2.9 5.9 6.6 1-4.8 4.7 1.2 6.6-5.9-3.1L6.1 21l1.2-6.6-4.8-4.7 6.6-1z",
  play: "M6 4v16l13-8z",
  clock: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2",
  grid: "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z",
  warmup: "M13 2 4 14h7l-1 8 10-13h-7z",
  history: "M3 3v18h18M6 15l4-5 4 3 6-8m-5 0h5v5",
  threshold: "M3 19 6 6h12l3 13",
  ramp: "M3 19 21 5M3 10V5h5m8 14h5v-5",
  hold: "M3 12h18M9 5h6M9 19h6",
  steps: "M2 19h6v-7h7V5h7",
  brake: "M3 5h6q1 14 12 14",
  timedTrail: "M2 18 5 5h4q4 10 13 13",
  gas: "M2 19c13 0 7-14 20-14",
  switch: "M2 6h5l10 12h5M2 18h5l3-3m4-6 3-3h5",
  target: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0",
  pedal: "M7 3h10l2 15-2 3H7l-2-3zM10 7h4m-5 4h6m-6 4h6",
  gear: "M10 3h4l.6 2.4 2 .9 2.2-1.2 2.6 3.3-1.6 1.8.2 2.3 2 1.5-1.5 3.8-2.5-.2-1.6 1.5-.1 2.2H8l-.4-2.4-1.8-1.3-2.3.2L2 14l2-1.5.2-2.3-1.6-1.8 2.6-3.3 2.2 1.2 2-.9z M15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 1 1 7 0",
  full: "M3 9V3h6m6 0h6v6M3 15v6h6m6 0h6v-6",
  minimize: "M4 12h16",
  maximize: "M5 5h14v14H5z",
  restore: "M4 8h12v12H4zM8 8V4h12v12h-4",
  arrow: "M4 12h16m-6-6 6 6-6 6",
  back: "M20 12H4m6-6-6 6 6 6",
  right: "m9 6 6 6-6 6",
  repeat: "M4 11a8 8 0 1 1 1 5 M4 5v6h6",
  pause: "M8 5v14m8-14v14",
  stop: "M5 5h14v14H5z",
  forward: "M4 5v14l11-7zM19 5v14",
  check: "m4 12 5 5L20 6",
  close: "m6 6 12 12M6 18 18 6",
  plus: "M12 5v14M5 12h14",
}
export function Icon({ name, size = 19 }: { name: keyof typeof paths; size?: number }) {
  return (
    <svg
      data-icon={name}
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={paths[name]} />
    </svg>
  )
}
