<!-- `v-customizable-option-item`, ported from resources/views/admin/catalog/products/edit/customizable-options.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VCustomizableOptionItem',
    emits: ['updateOption', 'removeOption'],

    props: ['title', 'option'],

    data() {
        return {
            optionItems: [],

            selectedOptionItem: {
                label: '',
                price: '0',
            },
        };
    },

    watch: {
        option: {
            handler: function (updatedOption) {
                if (! updatedOption.customizable_option_prices) {
                    return;
                }

                this.optionItems = updatedOption.customizable_option_prices.map(optionItem => {
                    return {
                        id: optionItem.id,
                        label: optionItem.label,
                        price: optionItem.price,
                    };
                });
            },

            deep: true,

            immediate: true,
        },
    },

    methods: {
        /**
         * Hand the option and its items to the parent, which opens its form when asked to.
         */
        updateOption(updateModal = true) {
            this.$emit('updateOption', {
                ...this.option,
                customizable_option_prices: this.optionItems,
                updateModal,
            });
        },

        /**
         * Ask the parent to remove the option.
         */
        removeOption() {
            this.$emit('removeOption', this.option);
        },

        /**
         * Add the item from the form, or apply it to the item being edited.
         */
        updateOrCreateOptionItem(params) {
            if (this.selectedOptionItem.id == undefined) {
                params.id = newCustomizableRowId('price_', this.optionItems);

                this.optionItems.push(params);
            } else {
                const indexToUpdate = this.optionItems.findIndex(optionItem => optionItem.id === this.selectedOptionItem.id);

                this.optionItems[indexToUpdate] = {
                    ...this.optionItems[indexToUpdate],
                    ...params,
                };
            }

            this.$emit('updateOption', {
                ...this.option,
                customizable_option_prices: this.optionItems,
                updateModal: false,
            });

            this.resetForm();

            this.$refs.updateCreateOptionItemModal.close();
        },

        /**
         * Remove the item once the removal is confirmed.
         */
        removeOptionItem(selectedOptionItem) {
            this.$emitter.emit('open-confirm-modal', {
                agree: () => {
                    this.optionItems = this.optionItems.filter(optionItem => optionItem.id != selectedOptionItem.id);

                    this.$emit('updateOption', {
                        ...this.option,
                        customizable_option_prices: this.optionItems,
                        updateModal: false,
                    });
                }
            });
        },

        /**
         * Reset the form to a new item.
         */
        resetForm() {
            this.selectedOptionItem = {
                label: '',
                price: '0',
            };
        },
    },
})
</script>

<template>
                <!-- Panel -->
                <div>
                    <!-- Panel Header -->
                    <div class="mb-2.5 flex justify-between gap-5 p-4">
                        <!-- Option Information -->
                        <div class="flex gap-2.5">
                            <i class="icon-drag cursor-grab text-xl transition-all hover:text-gray-700 dark:text-gray-300"></i>

                            <p
                                class="text-base font-semibold text-gray-800 dark:text-white"
                                :class="{'required': option.is_required == 1}"
                            >
                                {{ title }}
                            </p>
                        </div>

                        <!-- Option Action Buttons -->
                        <div class="flex items-center gap-x-5">
                            <!-- Open Add Option Item Modal -->
                            <p
                                class="cursor-pointer text-blue-600 transition-all hover:underline"
                                @click="$refs.updateCreateOptionItemModal.open()"
                            >
                                {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.option.add-btn') }}
    </p>

                            <!-- Edit Option -->
                            <p
                                class="cursor-pointer text-blue-600 transition-all hover:underline"
                                @click="updateOption"
                            >
                                {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.option.edit-btn') }}
    </p>

                            <!-- Remove Option -->
                            <p
                                class="cursor-pointer text-red-600 transition-all hover:underline"
                                @click="removeOption"
                            >
                                {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.option.delete-btn') }}
    </p>
                        </div>
                    </div>

                    <!-- Option Item Panel Content -->
                    <div
                        class="grid"
                        v-if="optionItems.length"
                    >
                        <!-- Option Item Draggable Items -->
                        <draggable
                            ghost-class="draggable-ghost"
                            v-bind="{animation: 200}"
                            handle=".icon-drag"
                            :list="optionItems"
                            item-key="id"
                            @end="updateOption(false)"
                        >
                            <template #item="{ element, index }">
                                <div class="flex justify-between gap-2.5 border-b border-slate-300 p-4 dark:border-gray-800">
                                    <!-- Hidden Attributes -->
                                    <input
                                        type="hidden"
                                        :name="'customizable_options[' + option.id + '][prices][' + element.id + '][label]'"
                                        :value="element.label"
                                    />

                                    <input
                                        type="hidden"
                                        :name="'customizable_options[' + option.id + '][prices][' + element.id + '][price]'"
                                        :value="element.price"
                                    />

                                    <input
                                        type="hidden"
                                        :name="'customizable_options[' + option.id + '][prices][' + element.id + '][sort_order]'"
                                        :value="index"
                                    />

                                    <!-- Option Item Information -->
                                    <div class="flex gap-2.5">
                                        <!-- Option Item Drag Icon -->
                                        <div>
                                            <i class="icon-drag cursor-grab text-xl transition-all hover:text-gray-700 dark:text-gray-300"></i>
                                        </div>

                                        <!-- Option Item Details -->
                                        <div class="grid place-content-start gap-1.5">
                                            <p class="text-base font-semibold text-gray-800 dark:text-white">
                                                {{ element.label }}
                                            </p>
                                        </div>
                                    </div>

                                    <!-- Option Item Actions -->
                                    <div class="grid place-content-start gap-1 ltr:text-right rtl:text-left">
                                        <!-- Option Item Price -->
                                        <p class="font-semibold text-gray-800 dark:text-white">
                                            {{ $admin.formatPrice(element.price) }}
                                        </p>

                                        <div class="flex gap-2">
                                            <!-- Edit Option Item -->
                                            <p
                                                class="cursor-pointer text-blue-600 transition-all hover:underline"
                                                @click="selectedOptionItem = element; $refs.updateCreateOptionItemModal.open()"
                                            >
                                                {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.option.edit-btn') }}
    </p>

                                            <!-- Remove Option Item -->
                                            <p
                                                class="cursor-pointer text-red-600 transition-all hover:underline"
                                                @click="removeOptionItem(element)"
                                            >
                                                {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.option.delete-btn') }}
    </p>
                                        </div>
                                    </div>
                                </div>
                            </template>
                        </draggable>
                    </div>

                    <!-- For Empty Option Item -->
                    <div
                        class="grid justify-center justify-items-center gap-3.5 px-2.5 py-10"
                        v-else
                    >
                        <!-- Placeholder Image -->
                        <img
                            :src="$asset('images/icon-add-product.svg')"
                            class="h-20 w-20 dark:mix-blend-exclusion dark:invert"
                        />

                        <!-- Add Information -->
                        <div class="flex flex-col items-center gap-1.5">
                            <p class="text-base font-semibold text-gray-400">
                                {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.option.empty-title') }}
    </p>

                            <p class="text-gray-400">
                                {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.option.empty-info') }}
    </p>
                        </div>

                        <div
                            class="secondary-button text-sm"
                            @click="$refs.updateCreateOptionItemModal.open()"
                        >
                            {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.option.add-btn') }}
    </div>
                    </div>
                </div>

                <!-- Add Option Item Form Modal -->
                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                    <form
                        @submit="handleSubmit($event, updateOrCreateOptionItem)"
                    >
                        <Dialog ref="updateCreateOptionItemModal"><template #header>
                                <p class="text-lg font-bold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.option.items.update-create.title') }}
    </p>
                            </template><template #content>
                                <div class="flex gap-2">
                                    <!-- Option Item Label -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.option.items.update-create.label') }}
    </FormLabel>
                                        <FormControl type="text" name="label" :value="selectedOptionItem.label" rules="required" :label="$t('admin::app.catalog.products.edit.types.simple.customizable-options.option.items.update-create.label')" />
                                        <FormError control-name="label" />
    </FormField>
                                    <!-- Option Item Price -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.products.edit.types.simple.customizable-options.option.items.update-create.price') }}
    </FormLabel>
                                        <FormControl type="price" name="price" :value="selectedOptionItem.price" rules="required|decimal|min_value:0" :label="$t('admin::app.catalog.products.edit.types.simple.customizable-options.option.items.update-create.price')" />
                                        <FormError control-name="price" />
    </FormField>
    </div>
                            </template><template #footer>
                                <!-- Save Button -->
                                <Button button-type="button" class="primary-button" :title="$t('admin::app.catalog.products.edit.types.simple.customizable-options.option.items.update-create.save-btn')" />
    </template>
                            <!-- Option Item Modal Header -->

                            <!-- Option Item Modal Content -->

                            <!-- Option Item Modal Footer -->

                        </Dialog>
    </form>
                </AdminForm>        
</template>
