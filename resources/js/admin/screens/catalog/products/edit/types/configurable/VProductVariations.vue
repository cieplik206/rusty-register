<!-- `v-product-variations`, ported from resources/views/admin/catalog/products/edit/types/configurable.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $t } from '@admin/runtime'
import VProductVariationItem from './VProductVariationItem.vue'
import VProductVariationsMassAction from './VProductVariationsMassAction.vue'

export default defineComponent({
    name: 'VProductVariations',
    components: { VProductVariationItem, VProductVariationsMassAction },

    props: ['errors'],

    data () {
        return {
            defaultId: parseInt(`${(((((($props().product !== undefined) && !($props().product == null)) && ($props().product?.additional !== undefined)) && !($props().product?.additional == null)) && ($props().product?.additional?.['default_variant_id'] !== undefined)) && !($props().product?.additional?.['default_variant_id'] == null) ? $props().product?.additional?.['default_variant_id'] : null)}`),

            variants: ($props().product?.variants),

            superAttributes: ($props().product?.super_attributes),

            selectedVariant: {
                id: null,
                name: '',
                sku: '',
                price: 0,
                status: 1,
                weight: 0,
                inventories: {},
                images: []
            },
        }
    },

    methods: {
        /**
         * Add a variant for the chosen options, unless one already exists for them.
         */
        addVariant(params, { resetForm }) {
            let filteredVariants = this.variants.filter((variant) => {
                let matchCount = 0;

                for (let key in params) {
                    if (variant[key] == params[key]) {
                        matchCount++;
                    }
                }

                return matchCount == this.superAttributes.length;
            })

            if (filteredVariants.length) {
                this.$emitter.emit('add-flash', { type: 'warning', message: `${$t('admin::app.catalog.products.edit.types.configurable.create.variant-already-exists')}` });

                return;
            }

            const optionIds = Object.values(params);

            this.variants.push(Object.assign({
                id: 'variant_' + this.variants.length,
                sku: `${$props().product?.sku}` + '-variant-' + optionIds.join('-'),
                name: '',
                price: 0,
                status: 1,
                weight: 0,
                inventories: {},
                images: []
            }, params));

            resetForm();

            this.$refs.variantCreateModal.close();
        },

        /**
         * Remove a variant once the admin has confirmed.
         */
        removeVariant(variant) {
            this.$emitter.emit('open-confirm-modal', {
                agree: () => {
                    this.variants.splice(this.variants.indexOf(variant), 1);
                },
            });
        },
    }
})
</script>

<template>
            <div class="box-shadow relative rounded-sm bg-white dark:bg-gray-900">
                <!-- Panel Header -->
                <div class="mb-2.5 flex flex-wrap justify-between gap-2.5 p-4">
                    <div class="flex flex-col gap-2">
                        <p class="text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.catalog.products.edit.types.configurable.title') }}
    </p>

                        <p class="text-xs font-medium text-gray-500 dark:text-gray-300">
                            {{ $t('admin::app.catalog.products.edit.types.configurable.info') }}
    </p>
                    </div>

                    <!-- Add Button -->
                    <div class="flex items-center gap-x-1">
                        <div
                            class="secondary-button"
                            @click="$refs.variantCreateModal.open()"
                        >
                            {{ $t('admin::app.catalog.products.edit.types.configurable.add-btn') }}
    </div>
                    </div>
                </div>

                <template v-if="$truthy($error('variants.variant_*.images.files.*'))">
    <p
                        class="mb-3 px-4 text-xs italic text-red-600"

                    >
                        {{ ($error('variants.variant_*.images.files.*')) }}
                    </p>
                </template>
                <template v-if="variants.length">
                    <!-- Mass Action Vue Component -->
                    <v-product-variations-mass-action
                        :super-attributes="superAttributes"
                        :variants="variants"
                     />

                    <!-- Panel Content -->
                    <div class="grid">
                        <v-product-variation-item
                            v-for='(variant, index) in variants'
                            :key="index"
                            :index="index"
                            :variant="variant"
                            :attributes="superAttributes"
                            @onRemoved="removeVariant"
                            :errors="errors"
                         />
                    </div>
                </template>

                <!-- For Empty Variations -->
                <template v-else>
                    <div class="grid justify-center justify-items-center gap-3.5 px-2.5 py-10">
                        <!-- Placeholder Image -->
                        <img
                            :src="$asset('images/icon-add-product.svg')"
                            class="h-20 w-20 dark:mix-blend-exclusion dark:invert"
                        />

                        <!-- Add Variants Information -->
                        <div class="flex flex-col items-center gap-1.5">
                            <p class="text-base font-semibold text-gray-400">
                                {{ $t('admin::app.catalog.products.edit.types.configurable.empty-title') }}
    </p>

                            <p class="text-gray-400">
                                {{ $t('admin::app.catalog.products.edit.types.configurable.empty-info') }}
    </p>
                        </div>

                        <!-- Add Row Button -->
                        <div
                            class="secondary-button text-sm"
                            @click="$refs.variantCreateModal.open()"
                        >
                            {{ $t('admin::app.catalog.products.edit.types.configurable.add-btn') }}
    </div>
                    </div>
                </template>

                <!-- Add Variant Form Modal -->
                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                    <form @submit="handleSubmit($event, addVariant)">
                        <!-- Customer Create Modal -->
                        <Dialog ref="variantCreateModal"><template #header>
                                <p class="text-lg font-bold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.products.edit.types.configurable.create.title') }}
    </p>
                            </template><template #content>
                                <FormField v-for="(attribute, index) in superAttributes">
                                    <FormLabel class="required">
                                        {{ attribute.admin_name }}
                                    </FormLabel>
                                    <v-field
                                        as="select"
                                        :name="attribute.code"
                                        class="custom-select flex min-h-9.75 w-full rounded-md border bg-white px-3 py-1.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                        :class="[errors[attribute.code] ? 'border border-red-500' : '']"
                                        rules="required"
                                        :label="attribute.admin_name"
                                    >
                                        <option
                                            v-for="option in attribute.options"
                                            :value="option.id"
                                        >
                                            {{ option.admin_name }}
                                        </option>
                                    </v-field>

                                    <v-error-message
                                        :name="attribute.code"
                                        v-slot="{ message }"
                                    >
                                        <p
                                            class="mt-1 text-xs italic text-red-600"
                                            v-text="message"
                                        >
                                        </p>
                                    </v-error-message>
                                </FormField>
    </template><template #footer>
                                <!-- Save Button -->
                                <Button button-type="button" class="primary-button" :title="$t('admin::app.catalog.products.edit.types.configurable.create.save-btn')" />
    </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>
    </form>
                </AdminForm>
    </div>
</template>
