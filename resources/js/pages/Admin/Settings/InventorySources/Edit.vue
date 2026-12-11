<!-- Ported from resources/views/admin/settings/inventory-sources/edit.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VSourceAddress from '../../../../admin/screens/settings/inventory-sources/edit/VSourceAddress.vue'
</script>

<template>
    <Head :title="$t('admin::app.settings.inventory-sources.edit.title')" />

        <AdminForm :action="$route('admin.settings.inventory_sources.update', $page.props.inventorySource?.id)" enctype="multipart/form-data" method="PUT" v-slot="{ meta, errors, setValues, setFieldError }">

            <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.settings.inventory-sources.edit.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.settings.inventory_sources.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.settings.inventory-sources.edit.back-btn') }}
    </a>

                    <!-- Save Inventory -->
                    <div class="flex items-center gap-x-2.5">
                        <button
                            type="submit"
                            class="primary-button"
                        >
                            {{ $t('admin::app.settings.inventory-sources.edit.save-btn') }}
    </button>
                    </div>
                </div>
            </div>

            <!-- Full Panel -->
            <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">

                <!-- Left Section -->
                <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                    <!-- General -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.settings.inventory-sources.edit.general') }}
    </p>

                        <!-- Code -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.inventory-sources.edit.code') }}
    </FormLabel>
                            <FormControl type="text" id="code" name="code" rules="required" :value="($old('code') ?? $page.props.inventorySource?.code)" :label="$t('admin::app.settings.inventory-sources.edit.code')" :placeholder="$t('admin::app.settings.inventory-sources.edit.code')" />
                            <FormError control-name="code" />
    </FormField>
                        <!-- Name -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.inventory-sources.edit.name') }}
    </FormLabel>
                            <FormControl type="text" id="name" name="name" rules="required" :value="($old('name') ?? $page.props.inventorySource?.name)" :label="$t('admin::app.settings.inventory-sources.edit.name')" :placeholder="$t('admin::app.settings.inventory-sources.edit.name')" />
                            <FormError control-name="name" />
    </FormField>
                        <!-- Description -->
                        <FormField>
                            <FormLabel>
                                {{ $t('admin::app.settings.inventory-sources.edit.description') }}
    </FormLabel>
                            <FormControl type="textarea" class="text-gray-600 dark:text-gray-300" id="description" name="description" :value="($old('description') ?? $page.props.inventorySource?.description)" :label="$t('admin::app.settings.inventory-sources.edit.description')" :placeholder="$t('admin::app.settings.inventory-sources.edit.description')" />
                            <FormError control-name="description" />
    </FormField>
    </div>

                    <!-- Contact Information -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.settings.inventory-sources.edit.contact-info') }}
    </p>

                        <!-- Contact Name -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.inventory-sources.edit.contact-name') }}
    </FormLabel>
                            <FormControl type="text" name="contact_name" id="contact_name" rules="required" :value="($old('contact_name') ?? $page.props.inventorySource?.contact_name)" :label="$t('admin::app.settings.inventory-sources.edit.contact-name')" :placeholder="$t('admin::app.settings.inventory-sources.edit.contact-name')" />
                            <FormError control-name="contact_name" />
    </FormField>
                        <!-- Contact Email -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.inventory-sources.edit.contact-email') }}
    </FormLabel>
                            <FormControl type="email" id="contact_email" name="contact_email" rules="required|email" :value="($old('contact_email') ?? $page.props.inventorySource?.contact_email)" :label="$t('admin::app.settings.inventory-sources.edit.contact-email')" :placeholder="$t('admin::app.settings.inventory-sources.edit.contact-email')" />
                            <FormError control-name="contact_email" />
    </FormField>
                        <!-- Contact Number -->
                        <FormField>
                            <FormLabel>
                                {{ $t('admin::app.settings.inventory-sources.edit.contact-number') }}
    </FormLabel>
                            <FormControl type="text" id="contact_number" name="contact_number" rules="required" :value="($old('contact_number') ?? $page.props.inventorySource?.contact_number)" :label="$t('admin::app.settings.inventory-sources.edit.contact-number')" :placeholder="$t('admin::app.settings.inventory-sources.edit.contact-number')" />
                            <FormError control-name="contact_number" />
    </FormField>
                        <!-- Contact Fax -->
                        <FormField class="mb-0!">
                            <FormLabel>
                                {{ $t('admin::app.settings.inventory-sources.edit.contact-fax') }}
    </FormLabel>
                            <FormControl type="text" id="contact_fax" name="contact_fax" :value="($old('contact_fax') ?? $page.props.inventorySource?.contact_fax)" :label="$t('admin::app.settings.inventory-sources.edit.contact-fax')" :placeholder="$t('admin::app.settings.inventory-sources.edit.contact-fax')" />
                            <FormError control-name="contact_fax" />
    </FormField>
    </div>

                    <!-- Create Inventory -->
                    <v-source-address />

                </div>

                <!-- Right Section -->
                <div class="flex w-90 max-w-full flex-col gap-2">

                    <!-- Settings -->
                    <Accordion><template #header>
                            <div class="flex items-center justify-between">
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.settings.inventory-sources.edit.settings') }}
    </p>
                            </div>
                        </template><template #content>
                            <!-- Latitude -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.settings.inventory-sources.edit.latitude') }}
    </FormLabel>
                                <FormControl type="text" id="latitude" name="latitude" :value="($old('latitude') ?? $page.props.inventorySource?.latitude)" :label="$t('admin::app.settings.inventory-sources.edit.latitude')" :placeholder="$t('admin::app.settings.inventory-sources.edit.latitude')" />
                                <FormError control-name="latitude" />
    </FormField>
                            <!-- Longitude -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.settings.inventory-sources.edit.longitude') }}
    </FormLabel>
                                <FormControl type="text" id="longitude" name="longitude" :value="($old('longitude') ?? $page.props.inventorySource?.longitude)" :label="$t('admin::app.settings.inventory-sources.edit.longitude')" :placeholder="$t('admin::app.settings.inventory-sources.edit.longitude')" />
                                <FormError control-name="longitude" />
    </FormField>
                            <!-- Priority -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.settings.inventory-sources.edit.priority') }}
    </FormLabel>
                                <FormControl type="text" id="priority" name="priority" :value="($old('priority') ?? $page.props.inventorySource?.priority)" :label="$t('admin::app.settings.inventory-sources.edit.priority')" :placeholder="$t('admin::app.settings.inventory-sources.edit.priority')" />
                                <FormError control-name="priority" />
                            </FormField>
                            <!-- Status -->
                            <FormField class="mb-0!">
                                <FormLabel>
                                    {{ $t('admin::app.settings.inventory-sources.edit.status') }}
    </FormLabel>

                                <FormControl type="hidden" name="status" value="0" />
                                <FormControl type="switch" name="status" value="1" :label="$t('admin::app.settings.inventory-sources.edit.status')" :placeholder="$t('admin::app.settings.inventory-sources.edit.status')" :checked="$truthy((($truthy($old('status')) ? $old('status') : $page.props.inventorySource?.status)))" />
                                <FormError control-name="status" />
    </FormField>
    </template>

                    </Accordion>

                </div>
            </div>

        </AdminForm>
</template>
