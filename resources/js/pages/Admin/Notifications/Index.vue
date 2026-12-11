<!-- Ported from resources/views/admin/notifications/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VNotificationList from '../../../admin/screens/notifications/index/VNotificationList.vue'
</script>

<template>
    <Head :title="$t('admin::app.notifications.title')" />

        <!-- Vue Component -->
        <v-notification-list />
</template>
