<!-- A Blade component the port has no Vue counterpart for: says so instead of failing the page. -->
<script setup lang="ts">
defineProps<{ name: string }>()
</script>

<template>
    <div class="rounded-md border border-dashed border-warning p-2 text-xs text-gray-600" data-missing-component :data-name="name">
        {{ name }}
    </div>
</template>
