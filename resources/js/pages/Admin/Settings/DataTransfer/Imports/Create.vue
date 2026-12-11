<!-- Ported from resources/views/admin/settings/data-transfer/imports/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import IncludeSettingsDataTransferImportsImages from '../../../../../admin/screens/settings/data-transfer/imports/images/Partial.vue'
</script>

<template>
    <Head :title="$t('admin::app.settings.data-transfer.imports.create.title')" />

        <!-- Page Title -->

        <AdminForm :action="$route('admin.settings.data_transfer.imports.store')" enctype="multipart/form-data" v-slot="{ meta, errors, setValues, setFieldError }">

            <!-- Page Header -->
            <div class="flex items-center justify-between">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.settings.data-transfer.imports.create.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.settings.data_transfer.imports.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.settings.data-transfer.imports.create.back-btn') }}
    </a>

                    <!-- Import Button. Saving now runs the import through to the end on its own, so it is confirmed first. The hidden submit is what is actually pressed, so the form still validates before anything is sent. -->
                    <button
                        type="button"
                        class="primary-button"
                        @click="$emitter.emit('open-confirm-modal', {
                            message: `${$t('admin::app.settings.data-transfer.imports.create.import-confirmation')}`,

                            agree: () => $refs['importSubmit'].click()
                        })"
                    >
                        {{ $t('admin::app.settings.data-transfer.imports.create.save-btn') }}
    </button>

                    <button
                        type="submit"
                        class="hidden"
                        ref="importSubmit"
                    ></button>
                </div>
            </div>

            <!-- Body Content -->
            <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                <!-- Left Container -->
                <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                    <!-- Setup Import Panel -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.settings.data-transfer.imports.create.general') }}
    </p>

                        <!-- Type -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.data-transfer.imports.create.type') }}
    </FormLabel>
                            <FormControl type="select" name="type" id="import-type" :value="($old('type') ?? 'products')" ref="importType" rules="required" :label="$t('admin::app.settings.data-transfer.imports.create.type')">
                                <template v-for="([code, importer], idx1) in $entries($config('importers'))" :key="idx1">
    <option :value="code">{{ $t(importer?.['title']) }}</option>
                                </template>
    </FormControl>
                            <!-- Source Sample Download Links -->
                            <div class="flex items-center mt-2.5">
                                <span>
                                    {{ $t('admin::app.settings.data-transfer.imports.create.download-sample') }}
    </span>

                                <Dropdown><template #toggle>
                                        <span class="cursor-pointer text-2xl icon-arrow-down"></span>
                                    </template><template #content>
                                        <div class="grid gap-2.5 max-md:my-0">
                                            <template v-for="(format, idx1) in $values($page.props.supportedFormats)" :key="idx1">
    <a
                                                    :href="`${$route('admin.settings.data_transfer.imports.download_sample', { 'type': ':type:', 'format': ':format:' })}`.replace(':type:', $refs['importType']?.value).replace(':format:', `${format}`)"
                                                    target="_blank"
                                                    id="source-sample-link"
                                                    class="cursor-pointer text-sm text-blue-600 transition-all hover:underline"
                                                >
                                                    {{ $upper(format) }}
                                                </a>
                                            </template>
    </div>
                                    </template>

                                </Dropdown>
    </div>

                            <FormError control-name="type" />
    </FormField>
                        <!-- Import File -->
                        <FormField class="mb-0!">
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.data-transfer.imports.create.file') }}
    </FormLabel>
                            <FormControl type="file" name="file" rules="required" :label="$t('admin::app.settings.data-transfer.imports.create.file')" />
                            <FormError control-name="file" />
    </FormField>
                    </div>

                    <!-- Product Images -->
                    <IncludeSettingsDataTransferImportsImages />

                </div>

                <!-- Right Container -->
                <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">

                    <!-- Settings Panel -->
                    <Accordion><template #header>
                            <div class="flex items-center justify-between">
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.settings.data-transfer.imports.create.settings') }}
    </p>
                            </div>
                        </template><template #content>
                            <!-- Action -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.data-transfer.imports.create.action') }}
    </FormLabel>
                                <FormControl type="select" name="action" id="action" :value="($old('action') ?? 'append')" rules="required" :label="$t('admin::app.settings.data-transfer.imports.create.action')">
                                    <option value="append">{{ $t('admin::app.settings.data-transfer.imports.create.create-update') }}</option>
                                    <option value="delete">{{ $t('admin::app.settings.data-transfer.imports.create.delete') }}</option>
                                </FormControl>
                                <FormError control-name="action" />
    </FormField>
                            <!-- Validation Strategy -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.data-transfer.imports.create.validation-strategy') }}
    </FormLabel>
                                <FormControl type="select" name="validation_strategy" id="validation_strategy" :value="($old('validation_strategy') ?? 'stop-on-errors')" rules="required" :label="$t('admin::app.settings.data-transfer.imports.create.validation-strategy')">
                                    <option value="stop-on-errors">{{ $t('admin::app.settings.data-transfer.imports.create.stop-on-errors') }}</option>
                                    <option value="skip-errors">{{ $t('admin::app.settings.data-transfer.imports.create.skip-errors') }}</option>
                                </FormControl>
                                <FormError control-name="validation_strategy" />
    </FormField>
                            <!-- Allowed Errors -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.data-transfer.imports.create.allowed-errors') }}
    </FormLabel>
                                <FormControl type="text" name="allowed_errors" :value="($old('allowed_errors') ?? 10)" rules="required" :label="$t('admin::app.settings.data-transfer.imports.create.allowed-errors')" :placeholder="$t('admin::app.settings.data-transfer.imports.create.allowed-errors')" />
                                <FormError control-name="allowed_errors" />
    </FormField>
                            <!-- CSV Field Separator -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.data-transfer.imports.create.field-separator') }}
    </FormLabel>
                                <FormControl type="text" name="field_separator" :value="($old('field_separator') ?? ',')" rules="required" :label="$t('admin::app.settings.data-transfer.imports.create.field-separator')" :placeholder="$t('admin::app.settings.data-transfer.imports.create.field-separator')" />
                                <FormError control-name="field_separator" />
    </FormField>
                            <!-- Process In Queue -->
                            <FormField class="mb-0!">
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.data-transfer.imports.create.process-in-queue') }}
    </FormLabel>
                                <FormControl type="switch" name="process_in_queue" id="maintenance-mode-status" :checked="false" />
                                <FormError control-name="process_in_queue" />
    </FormField>
    </template>

                    </Accordion>

                </div>
            </div>

        </AdminForm>
</template>
