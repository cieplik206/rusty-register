<!-- `v-customizable-options`, ported from resources/views/admin/catalog/products/edit/customizable-options.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $t } from '@admin/runtime'
import VCustomizableOptionItem from './VCustomizableOptionItem.vue'

export default defineComponent({
    name: 'VCustomizableOptions',
    components: { VCustomizableOptionItem },

    props: ['errors'],

    data() {
        return {
            types: {
                text: {
                    key: 'text',
                    canHaveMultiplePrices: false,
                    title: `${$t('admin::app.catalog.products.edit.types.simple.customizable-options.option.types.text.title')}`,
                },

                textarea: {
                    key: 'textarea',
                    canHaveMultiplePrices: false,
                    title: `${$t('admin::app.catalog.products.edit.types.simple.customizable-options.option.types.textarea.title')}`,
                },

                checkbox: {
                    key: 'checkbox',
                    canHaveMultiplePrices: true,
                    title: `${$t('admin::app.catalog.products.edit.types.simple.customizable-options.option.types.checkbox.title')}`,
                },

                radio: {
                    key: 'radio',
                    canHaveMultiplePrices: true,
                    title: `${$t('admin::app.catalog.products.edit.types.simple.customizable-options.option.types.radio.title')}`,
                },

                select: {
                    key: 'select',
                    canHaveMultiplePrices: true,
                    title: `${$t('admin::app.catalog.products.edit.types.simple.customizable-options.option.types.select.title')}`,
                },

                multiselect: {
                    key: 'multiselect',
                    canHaveMultiplePrices: true,
                    title: `${$t('admin::app.catalog.products.edit.types.simple.customizable-options.option.types.multiselect.title')}`,
                },

                date: {
                    key: 'date',
                    canHaveMultiplePrices: false,
                    title: `${$t('admin::app.catalog.products.edit.types.simple.customizable-options.option.types.date.title')}`,
                },

                datetime: {
                    key: 'datetime',
                    canHaveMultiplePrices: false,
                    title: `${$t('admin::app.catalog.products.edit.types.simple.customizable-options.option.types.datetime.title')}`,
                },

                time: {
                    key: 'time',
                    canHaveMultiplePrices: false,
                    title: `${$t('admin::app.catalog.products.edit.types.simple.customizable-options.option.types.time.title')}`,
                },

                file: {
                    key: 'file',
                    canHaveMultiplePrices: false,
                    title: `${$t('admin::app.catalog.products.edit.types.simple.customizable-options.option.types.file.title')}`,
                },
            },

            options: (($props().product?.customizable_options)),

            selectedOption: {
                label: '',
                type: 'select',
                is_required: 1,
                max_characters: null,
                supported_file_extensions: null,
                price: '0',
            },
        };
    },

    mounted() {
        this.options = this.options.map((option) => {
            if (! this.canHaveMultiplePrices(option.type)) {
                return {
                    id: option.id,
                    label: option.label,
                    type: option.type,
                    is_required: Number(option.is_required),
                    max_characters: option.max_characters,
                    supported_file_extensions: option.supported_file_extensions,
                    price_id: option.customizable_option_prices[0].id,
                    price: option.customizable_option_prices[0].price,
                    customizable_option_prices: option.customizable_option_prices,
                };
            }

            return {
                id: option.id,
                label: option.label,
                type: option.type,
                is_required: Number(option.is_required),
                max_characters: option.max_characters,
                supported_file_extensions: option.supported_file_extensions,
                price: '0',
                customizable_option_prices: option.customizable_option_prices,
            };
        });
    },

    methods: {
        /**
         * Add the option from the form, or apply it to the option being edited, starting its prices afresh
         * when the new type takes a single price where the old took several, or the other way round.
         */
        updateOrCreate(params) {
            if (this.selectedOption.id == undefined) {
                params.id = newCustomizableRowId('option_', this.options);

                if (! this.canHaveMultiplePrices(params.type)) {
                    params.price_id = 'price_0';
                }

                this.options.push(params);
            } else {
                params.id = this.selectedOption.id;

                const indexToUpdate = this.options.findIndex(option => option.id === this.selectedOption.id);

                if (this.canHaveMultiplePrices(this.options[indexToUpdate].type) !== this.canHaveMultiplePrices(params.type)) {
                    params.price_id = 'price_0';

                    params.customizable_option_prices = [];
                }

                this.options[indexToUpdate] = {
                    ...this.options[indexToUpdate],
                    ...params,
                };
            }

            this.resetForm();

            this.$refs.updateCreateOptionModal.close();
        },

        /**
         * Open the form on a copy of the option, so a change it is not saved with never reaches the list.
         */
        editOption(option) {
            this.selectedOption = { ...option };

            this.$refs.updateCreateOptionModal.open();
        },

        /**
         * Store the values an option item panel changed, or open the form for that option.
         */
        updateOption($event) {
            this.selectedOption = $event;

            if (! $event.updateModal) {
                const indexToUpdate = this.options.findIndex(option => option.id === this.selectedOption.id);

                this.options[indexToUpdate] = {
                    ...this.selectedOption,
                    customizable_option_prices: this.selectedOption.customizable_option_prices,
                };

                return;
            }

            this.$refs.updateCreateOptionModal.open();
        },

        /**
         * Remove the option once the removal is confirmed.
         */
        removeOption(option) {
            this.$emitter.emit('open-confirm-modal', {
                agree: () => {
                    let index = this.options.indexOf(option);

                    this.options.splice(index, 1);
                }
            });
        },

        /**
         * Reset the form to a new option.
         */
        resetForm() {
            this.selectedOption = {
                label: '',
                type: 'select',
                is_required: 1,
                price: '0',
            };
        },

        /**
         * Whether an option of the type holds several priced values rather than a single price.
         */
        canHaveMultiplePrices(type) {
            return this.types[type].canHaveMultiplePrices;
        },
    },
})
</script>

<template>
                <div class="box-shadow relative rounded-sm bg-white dark:bg-gray-900">
                    <!-- Option Panel Header -->
                    <div class="p-4 flex flex-col mb-2.5">
                        <div class="flex justify-between gap-5">
                            <!-- Option Title & Option Info -->
                            <div class="flex flex-col gap-2">
                                <p class="text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.title') }}
    </p>

                                <p class="text-xs font-medium text-gray-500 dark:text-gray-300">
                                    {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.info') }}
    </p>
                            </div>

                            <!-- Add Option Button -->
                            <div class="flex items-center gap-x-1">
                                <div
                                    class="secondary-button"
                                    @click="resetForm(); $refs.updateCreateOptionModal.open()"
                                >
                                    {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.add-btn') }}
    </div>
                            </div>
                        </div>

                        <!-- Backend Validations -->
                        <FormError control-name="customizable_options" />
    </div>

                    <!-- Option Panel Content -->
                    <div
                        class="grid"
                        v-if="options.length"
                    >
                        <draggable
                            ghost-class="draggable-ghost"
                            v-bind="{ animation: 200 }"
                            handle=".icon-drag"
                            :list="options"
                            item-key="id"
                        >
                            <template #item="{ element, index }">
                                <div>
                                    <!-- Hidden Attributes -->
                                    <input
                                        type="hidden"
                                        :name="'customizable_options[' + element.id + `][${$page.props.currentLocale?.code}][label]`"
                                        :value="element.label"
                                    />

                                    <input
                                        type="hidden"
                                        :name="'customizable_options[' + element.id + '][type]'"
                                        :value="element.type"
                                    />

                                    <input
                                        type="hidden"
                                        :name="'customizable_options[' + element.id + '][is_required]'"
                                        :value="element.is_required"
                                    />

                                    <input
                                        type="hidden"
                                        :name="'customizable_options[' + element.id + '][sort_order]'"
                                        :value="index"
                                    />

                                    <input
                                        type="hidden"
                                        :name="'customizable_options[' + element.id + '][max_characters]'"
                                        :value="element.max_characters"
                                        v-if="! canHaveMultiplePrices(element.type)"
                                    />

                                    <input
                                        type="hidden"
                                        :name="'customizable_options[' + element.id + '][supported_file_extensions]'"
                                        :value="element.supported_file_extensions"
                                        v-if="! canHaveMultiplePrices(element.type)"
                                    />

                                    <input
                                        type="hidden"
                                        :name="'customizable_options[' + element.id + '][prices][' + element.price_id + '][price]'"
                                        :value="element.price"
                                        v-if="! canHaveMultiplePrices(element.type)"
                                    />

                                    <!-- Single Price Option -->
                                    <div
                                        class="mb-2.5 flex justify-between gap-5 p-4"
                                        v-if="! canHaveMultiplePrices(element.type)"
                                    >
                                        <!-- Option Information -->
                                        <div class="flex gap-2.5">
                                            <i class="icon-drag cursor-grab text-xl transition-all hover:text-gray-700 dark:text-gray-300"></i>

                                            <p
                                                class="text-base font-semibold text-gray-800 dark:text-white"
                                                :class="{'required': element.is_required == 1}"
                                            >
                                                {{ (index + 1) + '. ' + element.label + ' - ' + types[element.type].title }}
                                            </p>
                                        </div>

                                        <!-- Option Action Buttons -->
                                        <div class="grid place-content-start gap-1 ltr:text-right rtl:text-left">
                                            <p class="font-semibold text-gray-800 dark:text-white">
                                                {{ $admin.formatPrice(element.price) }}
                                            </p>

                                            <div class="flex gap-2">
                                                <!-- Edit Option -->
                                                <p
                                                    class="cursor-pointer text-blue-600 transition-all hover:underline"
                                                    @click="editOption(element)"
                                                >
                                                    {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.option.edit-btn') }}
    </p>

                                                <!-- Remove Option -->
                                                <p
                                                    class="cursor-pointer text-red-600 transition-all hover:underline"
                                                    @click="removeOption(element)"
                                                >
                                                    {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.option.delete-btn') }}
    </p>
                                            </div>
                                        </div>
                                    </div>

                                    <!-- Multiple Price Option -->
                                    <v-customizable-option-item
                                        :key="index"
                                        :title="(index + 1) + '. ' + element.label + ' - ' + types[element.type].title"
                                        :option="element"
                                        @updateOption="updateOption($event)"
                                        @removeOption="removeOption($event)"
                                        v-else
                                     />
                                </div>
                            </template>
                        </draggable>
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

                        <!-- Add Information -->
                        <div class="flex flex-col items-center gap-1.5">
                            <p class="text-base font-semibold text-gray-400">
                                {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.empty-title') }}
    </p>

                            <p class="text-gray-400">
                                {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.empty-info') }}
    </p>
                        </div>

                        <!-- Update Create Option Item Modal -->
                        <div
                            class="secondary-button text-sm"
                            @click="resetForm(); $refs.updateCreateOptionModal.open()"
                        >
                            {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.add-btn') }}
    </div>
                    </div>

                    <!-- Add Option Form Modal -->
                    <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                        <form @submit="handleSubmit($event, updateOrCreate)">
                            <Dialog ref="updateCreateOptionModal"><template #header>
                                    <p class="text-lg font-bold text-gray-800 dark:text-white">
                                        {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.title') }}
    </p>
                                </template><template #content>
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.name') }}
    </FormLabel>
                                        <FormControl type="text" name="label" rules="required" :value="selectedOption.label" :label="$t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.name')" />
                                        <FormError control-name="label" />
    </FormField>
                                    <div class="flex gap-4">
                                        <FormField class="flex-1">
                                            <FormLabel class="required">
                                                {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.type') }}
    </FormLabel>
                                            <FormControl type="select" name="type" rules="required" v-model="selectedOption.type" :label="$t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.type')">
                                                <option
                                                    :value="type.key"
                                                    :key="key"
                                                    v-for="(type, key) in types"
                                                    v-text="type.title"
                                                >
                                                </option>
                                            </FormControl>
                                            <FormError control-name="type" />
    </FormField>
                                        <FormField class="flex-1">
                                            <FormLabel class="required">
                                                {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.is-required') }}
    </FormLabel>
                                            <FormControl type="select" name="is_required" rules="required" :value="selectedOption.is_required" :label="$t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.is-required')">
                                                <option value="1">
                                                    {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.yes') }}
    </option>

                                                <option value="0">
                                                    {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.no') }}
    </option>
                                            </FormControl>
                                            <FormError control-name="is_required" />
    </FormField>
    </div>

                                    <template v-if="! canHaveMultiplePrices(selectedOption.type)">
                                        <FormField v-if="['text', 'textarea'].includes(selectedOption.type)">
                                            <FormLabel class="required">
                                                {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.max-characters') }}
    </FormLabel>
                                            <FormControl type="text" name="max_characters" rules="required|numeric|min_value:1" :value="selectedOption.max_characters" :label="$t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.max-characters')" />
                                            <FormError control-name="max_characters" />
    </FormField>
                                        <FormField v-else-if="selectedOption.type == 'file'">
                                            <FormLabel class="required">
                                                {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.supported-file-extensions') }}
    </FormLabel>
                                            <FormControl type="text" name="supported_file_extensions" rules="required" :value="selectedOption.supported_file_extensions" :label="$t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.supported-file-extensions')" />
                                            <p class="mt-1 block text-xs italic leading-5 text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.supported-file-extensions-info') }}
    </p>

                                            <FormError control-name="supported_file_extensions" />
    </FormField>
                                        <FormField>
                                            <FormLabel class="required">
                                                {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.price') }}
    </FormLabel>
                                            <FormControl type="price" name="price" rules="required|decimal|min_value:0" :value="selectedOption.price" :label="$t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.price')" />
                                            <FormError control-name="price" />
    </FormField>
    </template>
                                </template><template #footer>
                                    <!-- Save Button -->
                                    <Button button-type="button" class="primary-button" :title="$t('admin::app.catalog.products.edit.types.simple.customizable-options.update-create.save-btn')" />
    </template>
                                <!-- Option Form Modal Header -->

                                <!-- Option Form Modal Content -->

                                <!-- Option Form Modal Footer -->

                            </Dialog>
    </form>
                    </AdminForm>
    </div>
</template>
