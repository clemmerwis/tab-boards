<script setup>
// The browser's own icon, read from the installed program. Until that is ready
// (or for a browser that is not installed here) a coloured initial stands in.
import { computed, ref, watch } from 'vue';
import { browsersById } from '../store.js';
import { fileUrl } from '../api.js';

const props = defineProps({ id: String, size: { type: Number, default: 16 } });

const COLORS = { chrome: '#e3b23c', brave: '#fb542b', edge: '#2aa4e8', firefox: '#ff8a2a', vivaldi: '#ef3939' };

const browser = computed(() => browsersById.value.get(props.id));
const failed = ref(false);
watch(
  () => browser.value?.icon,
  () => {
    failed.value = false;
  },
);
const initial = computed(() => (browser.value?.name || props.id || '?')[0].toUpperCase());
</script>

<template>
  <img
    v-if="browser?.icon && !failed"
    class="bb"
    :src="fileUrl(browser.icon)"
    :width="size"
    :height="size"
    draggable="false"
    @error="failed = true"
  />
  <span
    v-else
    class="bb bb-letter"
    :style="{
      width: size + 'px',
      height: size + 'px',
      background: COLORS[id] || '#6b6d7c',
      fontSize: Math.round(size * 0.62) + 'px',
    }"
    >{{ initial }}</span
  >
</template>
