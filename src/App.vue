<script setup>
import { watchEffect } from 'vue';
import { view, isTauri } from './api.js';
import { state } from './store.js';
import MainView from './views/MainView.vue';
import BoardView from './views/BoardView.vue';
import HandleView from './views/HandleView.vue';
import MenuHost from './components/MenuHost.vue';
import DialogHost from './components/DialogHost.vue';
import ToastHost from './components/ToastHost.vue';

document.body.classList.add('view-' + view);
if (!isTauri) document.body.classList.add('mock');

// How see-through the boards are is one setting shared by every window.
watchEffect(() => {
  const a = Number(state.value.settings?.opacity);
  document.documentElement.style.setProperty('--alpha', String(a >= 0.4 && a <= 1 ? a : 0.92));
});
</script>

<template>
  <HandleView v-if="view === 'handle'" />
  <BoardView v-else-if="view === 'board'" />
  <MainView v-else />
  <template v-if="view !== 'handle'">
    <MenuHost />
    <DialogHost />
    <ToastHost />
  </template>
</template>
