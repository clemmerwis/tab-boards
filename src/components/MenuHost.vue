<script setup>
import { computed, nextTick, ref, watch } from 'vue';
import { menu, closeMenu } from '../ui.js';
import Icon from './Icon.vue';
import BrowserBadge from './BrowserBadge.vue';

const el = ref(null);
const stack = ref([]);
const pos = ref({ left: 0, top: 0 });
const current = computed(() => stack.value[stack.value.length - 1]);

/** Keep the menu inside the window: prefer below the anchor, flip above when there is no room. */
function place() {
  const m = menu.value;
  if (!m || !el.value) return;
  const box = el.value.getBoundingClientRect();
  const pad = 6;
  const a = m.at;
  let left = a.alignRight ? a.right - box.width : a.left;
  let top = a.up ? a.top - 4 - box.height : a.bottom + 4;
  if (!a.up && top + box.height > innerHeight - pad && a.top - 4 - box.height >= pad) top = a.top - 4 - box.height;
  if (a.up && top < pad) top = Math.min(a.bottom + 4, innerHeight - pad - box.height);
  left = Math.max(pad, Math.min(left, innerWidth - pad - box.width));
  top = Math.max(pad, Math.min(top, innerHeight - pad - box.height));
  pos.value = { left, top };
}

watch(menu, async (m) => {
  stack.value = m ? [{ title: null, items: m.items }] : [];
  if (m) {
    await nextTick();
    place();
  }
});

async function pick(item) {
  if (item.disabled) return;
  if (item.children) {
    const items = typeof item.children === 'function' ? item.children() : item.children;
    stack.value = [...stack.value, { title: item.label, items }];
    await nextTick();
    place();
    return;
  }
  closeMenu();
  item.action?.();
}

async function back() {
  stack.value = stack.value.slice(0, -1);
  await nextTick();
  place();
}
</script>

<template>
  <div v-if="menu" class="menu-layer" @mousedown.self="closeMenu" @contextmenu.prevent="closeMenu">
    <div ref="el" class="menu" :style="{ left: pos.left + 'px', top: pos.top + 'px' }">
      <button v-if="stack.length > 1" class="mi back" @click="back">
        <Icon name="chevL" :size="14" /><span class="ml">{{ current.title }}</span>
      </button>
      <template v-for="(item, i) in current.items" :key="i">
        <div v-if="item.sep" class="msep" />
        <button v-else class="mi" :class="{ danger: item.danger, disabled: item.disabled }" @click="pick(item)">
          <BrowserBadge v-if="item.browser" :id="item.browser" :size="15" />
          <Icon v-else-if="item.icon" :name="item.icon" :size="15" />
          <span v-else class="mi-pad" />
          <span class="ml">{{ item.label }}</span>
          <span v-if="item.hint" class="mh">{{ item.hint }}</span>
          <Icon v-if="item.checked" name="check" :size="14" />
          <Icon v-if="item.children" name="chevR" :size="14" />
        </button>
      </template>
    </div>
  </div>
</template>
