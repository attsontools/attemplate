<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { darkTheme, NConfigProvider, NMessageProvider } from 'naive-ui';

import TemplateTool from './components/ecommerce/TemplateTool.vue';
import { darkOverrides, lightOverrides } from './theme';

const theme = ref(document.documentElement.dataset.theme === 'light' ? 'light' : 'dark');
const naiveTheme = computed(() => theme.value === 'dark' ? darkTheme : null);
const themeOverrides = computed(() => theme.value === 'dark' ? darkOverrides : lightOverrides);
let themeObserver: MutationObserver | undefined;

onMounted(() => {
  themeObserver = new MutationObserver(() => {
    theme.value = document.documentElement.dataset.theme === 'light' ? 'light' : 'dark';
  });
  themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
});

onUnmounted(() => themeObserver?.disconnect());
</script>

<template>
  <n-config-provider :theme="naiveTheme" :theme-overrides="themeOverrides">
    <n-message-provider>
      <main class="template-app">
        <TemplateTool />
      </main>
    </n-message-provider>
  </n-config-provider>
</template>

<style>
html,
body,
#app {
  min-height: 100vh;
  margin: 0;
}

.template-app {
  min-height: 100vh;
  padding: 16px;
  background: var(--bg-base);
  color: var(--text);
}
</style>

