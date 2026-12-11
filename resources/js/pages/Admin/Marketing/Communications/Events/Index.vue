<!-- Ported from resources/views/admin/marketing/communications/events/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VEvents from '../../../../../admin/screens/marketing/communications/events/index/VEvents.vue'
</script>

<template>
    <Head :title="$t('admin::app.marketing.communications.events.index.title')" />

        <v-events />
</template>
