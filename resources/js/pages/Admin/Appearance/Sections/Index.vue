<!-- Ported from resources/views/admin/appearance/sections/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.appearance.sections.index.title')" />

        <SectionEditor :sections="$page.props.sections" :section-types="$page.props.sectionTypes" :theme-name="$page.props.scopedThemeName" :channels="$page.props.channelOptions" :channel-id="$page.props.scopedChannel?.id" :locales="$page.props.localeOptions" :locale-code="$page.props.scopedLocale?.code" :preview-url="$page.props.previewUrl" :reorder-url="$route('admin.appearance.sections.reorder')" :store-url="$route('admin.appearance.sections.store', { 'code': $page.props.scopedTheme, 'channel': $page.props.scopedChannel?.code })" :publish-url="$page.props.publishUrl" :discard-url="$page.props.discardUrl" :urls="$page.props.urls" />
</template>
