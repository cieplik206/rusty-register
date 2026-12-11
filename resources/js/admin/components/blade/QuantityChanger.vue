<!-- `admin::quantity-changer`. -->
<script setup lang="ts">
import VQuantityChanger from '../internal/quantity-changer/VQuantityChanger.vue'

withDefaults(defineProps<{ name?: string; value?: number | string }>(), { name: '', value: 1 })
</script>

<template>
    <VQuantityChanger class="flex items-center border dark:border-gray-300" :name="name" :value="String(value)" />
</template>
