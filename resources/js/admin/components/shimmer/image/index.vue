<!-- Ported from resources/views/admin/components/shimmer/image/index.html -->
<script setup lang="ts">
defineProps<{ attrs?: any }>()
</script>

<template>
    <v-shimmer-image v-bind="$attrString($attributes($props.attrs))" >
        <div v-bind="$attrString($attributes($props.attrs)?.merge?.({ 'class': 'shimmer bg-neutral-100' }))" ></div>
    </v-shimmer-image>
</template>
