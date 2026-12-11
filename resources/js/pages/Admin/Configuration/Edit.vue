<!-- Ported from resources/views/admin/configuration/edit.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import IncludeConfigurationFieldType from '../../../admin/screens/configuration/field-type/Partial.vue'
</script>

<template>
    <Head :title="$cat('\n        ', (($systemConfig()?.getActiveConfigurationItem?.())?.getName?.()), '\n    ')" />

        <!-- Configuration Form Fields -->
        <AdminForm action="" enctype="multipart/form-data" v-slot="{ meta, errors, setValues, setFieldError }">
            <!-- Save Inventory -->
            <div class="mt-3.5 flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p
                    class="text-xl font-bold text-gray-800 dark:text-white"

                >
                    {{ (($systemConfig()?.getActiveConfigurationItem?.())?.getName?.()) }}
                </p>

                <!-- Save Inventory -->
                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.configuration.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.configuration.index.back-btn') }}
    </a>

                    <template v-if="$truthy(($systemConfig()?.getActiveConfigurationItem?.())?.showsSaveButton?.())">
    <button
                            type="submit"
                            class="primary-button"
                        >
                            {{ $t('admin::app.configuration.index.save-btn') }}
    </button>
                    </template>
    </div>
            </div>

            <template v-if="$truthy(($systemConfig()?.getActiveConfigurationItem?.())?.showsChannelSwitcher?.()) || $truthy(($systemConfig()?.getActiveConfigurationItem?.())?.showsLocaleSwitcher?.())">
    <div class="mt-7 flex items-center justify-between gap-4 max-md:flex-wrap">
                    <div class="flex items-center gap-x-1">
                        <!-- Channel Switcher -->
                        <template v-if="$truthy(($systemConfig()?.getActiveConfigurationItem?.())?.showsChannelSwitcher?.())">
    <Dropdown :class="($len(($core.getAllChannels())) <= 1 ? 'hidden' : '')" :slot-attrs="{ 'content': { 'class': 'p-0!' } }"><template #toggle>
                                    <button
                                        type="button"
                                        class="transparent-button px-1 py-1.5 hover:bg-gray-200 focus:bg-gray-200 dark:text-white dark:hover:bg-gray-800 dark:focus:bg-gray-800"
                                    >
                                        <span class="icon-store text-2xl"></span>

                                        <span>{{ ($core.getRequestedChannel())?.name }}</span>

                                        <input
                                            type="hidden"
                                            name="channel"
                                            :value="($core.getRequestedChannel())?.code"
                                        />

                                        <span class="icon-sort-down text-2xl"></span>
                                    </button>
                                </template><template #content>
                                    <template v-for="(channel, idx1) in $values(($core.getAllChannels()))" :key="idx1">
    <a
                                            :href="`?${$httpBuildQuery({ 'channel': channel?.code, 'locale': ((((((channel !== undefined) && !(channel == null)) && (channel?.default_locale !== undefined)) && !(channel?.default_locale == null)) && (channel?.default_locale?.code !== undefined)) && !(channel?.default_locale?.code == null) ? channel?.default_locale?.code : ($core.getRequestedLocale())?.code) })}`"
                                            class="flex cursor-pointer gap-2.5 px-5 py-2 text-base hover:bg-gray-100 dark:text-white dark:hover:bg-gray-950"

                                        >
                                            {{ channel?.name }}
                                        </a>
                                    </template>
    </template>
                                <!-- Dropdown Toggler -->

                                <!-- Dropdown Content -->

                            </Dropdown>
    </template>
                        <!-- Locale Switcher -->
                        <template v-if="$truthy(($systemConfig()?.getActiveConfigurationItem?.())?.showsLocaleSwitcher?.())">
    <Dropdown :class="($len(($core.getRequestedChannel())?.locales) <= 1 ? 'hidden' : '')" :slot-attrs="{ 'content': { 'class': 'p-0!' } }"><template #toggle>
                                    <button
                                        type="button"
                                        class="transparent-button px-1 py-1.5 hover:bg-gray-200 focus:bg-gray-200 dark:text-white dark:hover:bg-gray-800 dark:focus:bg-gray-800"
                                    >
                                        <span class="icon-language text-2xl"></span>

                                        <span>{{ ($core.getRequestedLocale())?.name }}</span>

                                        <input
                                            type="hidden"
                                            name="locale"
                                            :value="($core.getRequestedLocale())?.code"
                                        />

                                        <span class="icon-sort-down text-2xl"></span>
                                    </button>
                                </template><template #content>
                                    <template v-for="(locale, idx1) in $iter($sort(($core.getRequestedChannel())?.locales, { attribute: 'name' }))" :key="idx1">
    <a
                                            :href="`?${$httpBuildQuery({ 'channel': ($core.getRequestedChannel())?.code, 'locale': locale?.code })}`"
                                            :class="`flex gap-2.5 px-5 py-2 text-base  cursor-pointer hover:bg-gray-100 dark:hover:bg-gray-950 dark:text-white ${(locale?.code == ($core.getRequestedLocale())?.code ? 'bg-gray-100 dark:bg-gray-950' : '')}`"

                                        >
                                            {{ locale?.name }}
                                        </a>
                                    </template>
    </template>
                                <!-- Dropdown Toggler -->

                                <!-- Dropdown Content -->

                            </Dropdown>
    </template>
    </div>
                </div>
            </template>
            <div :class="`mt-6 grid gap-10 max-xl:gap-4 ${($truthy(($systemConfig()?.getActiveConfigurationItem?.())?.showsTitleSection?.()) ? 'grid-cols-[1fr_2fr] max-xl:grid-cols-1' : 'grid-cols-1')}`">
                <template v-for="(child, idx1) in $values(($systemConfig()?.getActiveConfigurationItem?.())?.getChildren?.())" :key="idx1">
    <template v-if="$truthy(($systemConfig()?.getActiveConfigurationItem?.())?.showsTitleSection?.())">
    <div class="grid content-start gap-2.5">
                            <p class="text-base font-semibold text-gray-600 dark:text-gray-300">
                                {{ child?.getName?.() }}
                            </p>

                            <p class="leading-[140%] text-gray-600 dark:text-gray-300">
                                {{ child?.getInfo?.() }}
                            </p>
                        </div>
                    </template>
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <template v-for="(field, idx2) in $values(child?.getFields?.())" :key="idx2">
    <template v-if="(field?.getType?.() == 'blade') && $truthy($viewExists(field?.getPath?.()))">
    <component :is="$include($replace(field?.getPath?.(), '::', '.'))" :scope="{ activeConfiguration: ($systemConfig()?.getActiveConfigurationItem?.()), channels: ($core.getAllChannels()), child, currentChannel: ($core.getRequestedChannel()), currentLocale: ($core.getRequestedLocale()), field, name: (($systemConfig()?.getActiveConfigurationItem?.())?.getName?.()) }" />
                            </template><template v-else>
                                <IncludeConfigurationFieldType :scope="{ activeConfiguration: ($systemConfig()?.getActiveConfigurationItem?.()), channels: ($core.getAllChannels()), child, currentChannel: ($core.getRequestedChannel()), currentLocale: ($core.getRequestedLocale()), field, name: (($systemConfig()?.getActiveConfigurationItem?.())?.getName?.()) }" />
    </template>
    </template>
    </div>
                </template>
    </div>
        </AdminForm>
</template>
