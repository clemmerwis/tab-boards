<script setup>
// The small always-on-top icon at the screen edge.
//   click        bring every board to the front (or tuck them away if you were just in one)
//   right-click  the tab list
//   drag         move the handle

import { invoke, win } from '../api.js';
import Icon from '../components/Icon.vue';

const toggle = () => invoke('toggle_boards');
</script>

<template>
  <div
    class="handle"
    title="Show or hide the boards (Ctrl+Alt+B). Right-click: tab list. Drag to move."
    @mousedown="win.dragOnMove($event, toggle)"
    @contextmenu.prevent="invoke('show_main')"
  >
    <Icon name="grid" :size="17" />
  </div>
</template>
