<!-- `v-bundle-options`, ported from resources/views/admin/catalog/products/edit/types/bundle.html -->
<script>
import { defineComponent } from 'vue'
import { $props } from '@admin/runtime'
import VBundleOptionItem from './VBundleOptionItem.vue'

export default defineComponent({
    name: 'VBundleOptions',
    components: { VBundleOptionItem },

    props: ['errors'],

    data() {
        return {
            options: (($props().product?.bundle_options)),

            selectedOption: {
                label: '',
                type: 'select',
                is_required: 1,
                bundle_option_products: []
            }
        }
    },

    methods: {
        updateOrCreate(params) {
            if (this.selectedOption.id == undefined) {
                params.id = 'option_' + this.options.length;

                params.bundle_option_products = [];

                this.options.push(params);
            } else {
                const indexToUpdate = this.options.findIndex(option => option.id === this.selectedOption.id);

                this.options[indexToUpdate] = {
                    ...this.selectedOption,
                    ...params
                };
            }

            this.resetForm();

            this.$refs.updateCreateOptionModal.close();
        },

        removeOption(option) {
            this.$emitter.emit('open-confirm-modal', {
                agree: () => {
                    let index = this.options.indexOf(option);

                    this.options.splice(index, 1);
                }
            });
        },

        resetForm() {
            this.selectedOption = {
                label: '',
                type: 'select',
                is_required: 1,
                bundle_option_products: []
            };
        },
    }
})
</script>

<template>
            <div class="box-shadow relative rounded-sm bg-white dark:bg-gray-900">
                <!-- Panel Header -->
                <div class="mb-2.5 flex justify-between gap-5 p-4">
                    <div class="flex flex-col gap-2">
                        <p class="text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.catalog.products.edit.types.bundle.title') }}
    </p>

                        <p class="text-xs font-medium text-gray-500 dark:text-gray-300">
                            {{ $t('admin::app.catalog.products.edit.types.bundle.info') }}
    </p>
                    </div>

                    <!-- Add Button -->
                    <div class="flex items-center gap-x-1">
                        <div
                            class="secondary-button"
                            @click="resetForm(); $refs.updateCreateOptionModal.open()"
                        >
                            {{ $t('admin::app.catalog.products.edit.types.bundle.add-btn') }}
    </div>
                    </div>
                </div>

                <!-- Panel Content -->
                <div
                    class="grid"
                    v-if="options.length"
                >
                    <!-- Bundle Option Component -->
                    <v-bundle-option-item
                        v-for='(option, index) in options'
                        :key="index"
                        :index="index"
                        :option="option"
                        :errors="errors"
                        @onEdit="selectedOption = $event; $refs.updateCreateOptionModal.open()"
                        @onRemove="removeOption($event)"
                     />
                </div>

                <!-- For Empty Option -->
                <div
                    class="grid justify-center justify-items-center gap-3.5 px-2.5 py-10"
                    v-else
                >
                    <!-- Placeholder Image -->
                    <img
                        :src="$asset('images/icon-options.svg')"
                        class="h-20 w-20 rounded-sm border border-dashed dark:border-gray-800 dark:mix-blend-exclusion dark:invert"
                    />

                    <!-- Add Variants Information -->
                    <div class="flex flex-col items-center gap-1.5">
                        <p class="text-base font-semibold text-gray-400">
                            {{ $t('admin::app.catalog.products.edit.types.bundle.empty-title') }}
    </p>

                        <p class="text-gray-400">
                            {{ $t('admin::app.catalog.products.edit.types.bundle.empty-info') }}
    </p>
                    </div>

                    <div
                        class="secondary-button text-sm"
                        @click="resetForm(); $refs.updateCreateOptionModal.open()"
                    >
                        {{ $t('admin::app.catalog.products.edit.types.bundle.add-btn') }}
    </div>
                </div>

                <!-- Add Option Form Modal -->
                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                    <form @submit="handleSubmit($event, updateOrCreate)">
                        <!-- Customer Create Modal -->
                        <Dialog ref="updateCreateOptionModal"><template #header>
                                <p class="text-lg font-bold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.products.edit.types.bundle.update-create.title') }}
    </p>
                            </template><template #content>
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.catalog.products.edit.types.bundle.update-create.name') }}
    </FormLabel>
                                    <FormControl type="text" name="label" rules="required" :value="selectedOption.label" :label="$t('admin::app.catalog.products.edit.types.bundle.update-create.name')" />
                                    <FormError control-name="label" />
    </FormField>
                                <div class="flex gap-4">
                                    <!-- Type -->
                                    <FormField class="flex-1">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.products.edit.types.bundle.update-create.type') }}
    </FormLabel>
                                        <FormControl type="select" name="type" rules="required" :value="selectedOption.type" :label="$t('admin::app.catalog.products.edit.types.bundle.update-create.type')">
                                            <option value="select">
                                                {{ $t('admin::app.catalog.products.edit.types.bundle.update-create.select') }}
    </option>

                                            <option value="radio">
                                                {{ $t('admin::app.catalog.products.edit.types.bundle.update-create.radio') }}
    </option>

                                            <option value="checkbox">
                                                {{ $t('admin::app.catalog.products.edit.types.bundle.update-create.checkbox') }}
    </option>

                                            <option value="multiselect">
                                                {{ $t('admin::app.catalog.products.edit.types.bundle.update-create.multiselect') }}
    </option>
                                        </FormControl>
                                        <FormError control-name="type" />
    </FormField>
                                    <!-- Is Required -->
                                    <FormField class="flex-1">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.products.edit.types.bundle.update-create.is-required') }}
    </FormLabel>
                                        <FormControl type="select" name="is_required" rules="required" :value="selectedOption.is_required" :label="$t('admin::app.catalog.products.edit.types.bundle.update-create.is-required')">
                                            <option value="1">
                                                {{ $t('admin::app.catalog.products.edit.types.bundle.update-create.yes') }}
    </option>

                                            <option value="0">
                                                {{ $t('admin::app.catalog.products.edit.types.bundle.update-create.no') }}
    </option>
                                        </FormControl>
                                        <FormError control-name="is_required" />
    </FormField>
    </div>
                            </template><template #footer>
                                <!-- Save Button -->
                                <Button button-type="button" class="primary-button" :title="$t('admin::app.catalog.products.edit.types.bundle.update-create.save-btn')" />
    </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>
    </form>
                </AdminForm>
    </div>
</template>
