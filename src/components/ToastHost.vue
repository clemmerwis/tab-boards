<script setup>
import { toasts, dismissToast } from '../ui.js';

function run(t) {
  dismissToast(t.id);
  t.run?.();
}
</script>

<template>
  <div class="toasts">
    <TransitionGroup name="toast">
      <div v-for="t in toasts" :key="t.id" class="toast" :class="t.kind">
        <span>{{ t.text }}</span>
        <button v-if="t.action" class="toast-a" @click="run(t)">{{ t.action }}</button>
      </div>
    </TransitionGroup>
  </div>
</template>
