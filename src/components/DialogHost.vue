<script setup>
import { nextTick, ref, watch } from 'vue';
import { dialog } from '../ui.js';

const value = ref('');
const input = ref(null);

watch(dialog, async (d) => {
  if (!d) return;
  value.value = d.value || '';
  await nextTick();
  if (d.input && input.value) {
    input.value.focus();
    input.value.select();
  }
});

function finish(result) {
  const d = dialog.value;
  dialog.value = null;
  d?.resolve(result);
}

const ok = () => finish(dialog.value.input ? value.value : true);
const cancel = () => finish(dialog.value.input ? null : false);
</script>

<template>
  <div v-if="dialog" class="dlg-layer" @mousedown.self="cancel" @keydown.esc.stop="cancel">
    <form class="dlg" @submit.prevent="ok">
      <div class="dlg-t">{{ dialog.title }}</div>
      <div v-if="dialog.body" class="dlg-b">{{ dialog.body }}</div>
      <input v-if="dialog.input" ref="input" v-model="value" class="field" :placeholder="dialog.placeholder || ''" spellcheck="false" />
      <div v-if="dialog.help" class="dlg-h">{{ dialog.help }}</div>
      <div class="dlg-a">
        <button type="button" class="btn" @click="cancel">Cancel</button>
        <button type="submit" class="btn primary" :class="{ danger: dialog.danger }">{{ dialog.okLabel || 'OK' }}</button>
      </div>
    </form>
  </div>
</template>
