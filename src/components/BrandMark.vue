<script setup lang="ts">
withDefaults(defineProps<{ size?: number }>(), { size: 44 });
</script>

<template>
  <span
    class="brand-mark"
    :style="{
      width: `${size}px`,
      height: `${size}px`,
      borderRadius: `${Math.round(size * 0.31)}px`,
    }"
    aria-hidden="true"
  >
    <svg viewBox="0 0 64 64" role="presentation">
      <path
        d="M7 36c0-11 8-19 20-19 10 0 18 5 22 13l11-8v22l-11-8c-4 9-12 14-22 14-12 0-20-6-20-14Z"
        fill="#fff"
      />
      <path
        d="M11.5 38.5c4.5 7.5 12 10.6 20.5 9 6.1-1.2 10.3-4.3 13-7.8-3.2 2-7.2 3.1-11.8 3.1-8.4 0-15.4-1.4-21.7-4.3Z"
        fill="#c9eef8"
        opacity=".92"
      />
      <circle cx="25" cy="33" r="2.6" fill="#247b9d" />
      <path
        d="M12.5 39.5c2.6 2.2 5.9 3.1 9 2.8"
        fill="none"
        stroke="#2e8bae"
        stroke-width="2.2"
        stroke-linecap="round"
      />
      <path
        d="M24 14.8c-2.5-3.1-6.4-2.3-6.4.8 0 2.8 3 4.7 6.4 7.1 3.4-2.4 6.4-4.3 6.4-7.1 0-3.1-3.9-3.9-6.4-.8Z"
        fill="#fff"
        opacity=".96"
      />
      <circle cx="17.2" cy="8.4" r="1.5" fill="#fff" opacity=".72" />
      <circle cx="30.8" cy="8.9" r="1" fill="#fff" opacity=".58" />
    </svg>
  </span>
</template>

<style scoped>
.brand-mark {
  position: relative;
  display: inline-grid;
  flex: none;
  place-items: center;
  overflow: hidden;
  background:
    radial-gradient(circle at 22% 12%, rgb(255 255 255 / 28%), transparent 38%),
    linear-gradient(145deg, #59bfdc 0%, #3296bb 54%, #24799b 100%);
  box-shadow:
    0 8px 20px rgb(34 125 159 / 22%),
    inset 0 1px 0 rgb(255 255 255 / 22%);
}

.brand-mark svg {
  display: block;
  width: 100%;
  height: 100%;
}
</style>
