<!-- Ported from resources/views/admin/components/shimmer/tinymce/index.html -->
<script setup lang="ts">
defineProps<{ attrs?: any }>()
</script>

<template>
    <div v-bind="$attrString($attributes($props.attrs)?.merge?.({ 'class': 'shimmer block bg-neutral-100' }))" >

    </div>
</template>
