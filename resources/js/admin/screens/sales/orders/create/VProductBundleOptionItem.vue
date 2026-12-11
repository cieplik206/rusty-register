<!-- `v-product-bundle-option-item`, ported from resources/views/admin/sales/orders/create.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VProductBundleOptionItem',
    props: ['option', 'errors'],

    data: function() {
        return {
            selectedProduct: (this.option.type == 'checkbox' || this.option.type == 'multiselect')  ? [] : null,
        };
    },

    computed: {
        productQty: function() {
            let qty = 0;

            this.option.products.forEach((product, key) => {
                if (this.selectedProduct == product.id) {
                    qty =  this.option.products[key].qty;
                }
            });

            return qty;
        }
    },

    watch: {
        selectedProduct: function (value) {
            this.$emit('onProductSelected', value);
        }
    },

    created: function() {
        for (var key in this.option.products) {
            if (! this.option.products[key].is_default)
                continue;

            if (this.option.type == 'checkbox' || this.option.type == 'multiselect') {
                this.selectedProduct.push(this.option.products[key].id)
            } else {
                this.selectedProduct = this.option.products[key].id
            }
        }
    },

    methods: {
        qtyUpdated: function(qty) {
            if (! this.option.products.find(data => data.id == this.selectedProduct)) {
                return;
            }

            this.option.products.find(data => data.id == this.selectedProduct).qty = qty;
        }
    }
})
</script>

<template>
            <div class="border-b border-[#E9E9E9] p-4">
                <FormField>
                    <!-- Dropdown Options Container -->
                    <FormLabel class="mt-0!" :class="{ 'required': option.is_required }">
                        {{ option.label }}
                    </FormLabel>
                    <template v-if="option.type == 'select'">
                        <FormControl type="select" :name="'bundle_options[' + option.id + '][]'" :rules="{'required': option.is_required}" v-model="selectedProduct" :label="option.label">
                            <option
                                value="0"
                                v-if="! option.is_required"
                            >
                                {{ $t('admin::app.sales.orders.create.types.bundle.none') }}
    </option>

                            <option
                                v-for="product in option.products"
                                :value="product.id"
                            >
                                {{ product.name + ' + ' + product.price.final.formatted_price }}
                            </option>
                        </FormControl>
    </template>

                    <template v-if="option.type == 'multiselect'">
                        <FormControl type="select" :name="'bundle_options[' + option.id + '][]'" :rules="{'required': option.is_required}" v-model="selectedProduct" :label="option.label" :multiple="true">
                            <option
                                value="0"
                                v-if="! option.is_required"
                            >
                                {{ $t('admin::app.sales.orders.create.types.bundle.none') }}
    </option>

                            <option
                                v-for="product in option.products"
                                :value="product.id"
                                :selected="value && value.includes(product.id)"
                            >
                                {{ product.name + ' + ' + product.price.final.formatted_price }}
                            </option>
                        </FormControl>
    </template>

                    <template v-if="option.type == 'radio'">
                        <div class="grid gap-2">
                            <!-- None radio option if option is not required -->
                            <div
                                class="flex select-none gap-x-4"
                                v-if="! option.is_required"
                            >
                                <FormControl type="radio" :name="'bundle_options[' + option.id + '][]'" :for="'bundle_options[' + option.id + '][' + index + ']'" :id="'bundle_options[' + option.id + '][' + index + ']'" value="0" v-model="selectedProduct" :rules="{'required': option.is_required}" :label="option.label" />
                                <label
                                    class="cursor-pointer text-sm text-[#6E6E6E] dark:text-gray-300"
                                    :for="'bundle_options[' + option.id + '][' + index + ']'"
                                >
                                    {{ $t('admin::app.sales.orders.create.types.bundle.none') }}
    </label>
                            </div>

                            <!-- Options -->
                            <div
                                class="flex select-none items-center gap-x-4"
                                v-for="(product, index) in option.products"
                            >
                                <FormControl type="radio" :name="'bundle_options[' + option.id + '][]'" :for="'bundle_options[' + option.id + '][' + index + ']'" :id="'bundle_options[' + option.id + '][' + index + ']'" :value="product.id" v-model="selectedProduct" :rules="{'required': option.is_required}" :label="option.label" />
                                <label
                                    class="cursor-pointer text-sm text-[#6E6E6E] dark:text-gray-300"
                                    :for="'bundle_options[' + option.id + '][' + index + ']'"
                                >
                                    {{ product.name }}

                                    <span class="text-black dark:text-white">
                                        {{ '+ ' + product.price.final.formatted_price }}
                                    </span>
                                </label>
                            </div>
                        </div>
                    </template>

                    <template v-if="option.type == 'checkbox'">
                        <div class="grid gap-2">
                            <!-- Options -->
                            <div
                                class="flex select-none items-center gap-x-4"
                                v-for="(product, index) in option.products"
                            >
                                <FormControl type="checkbox" :name="'bundle_options[' + option.id + '][]'" :for="'bundle_options[' + option.id + '][' + index + ']'" :id="'bundle_options[' + option.id + '][' + index + ']'" :value="product.id" v-model="selectedProduct" :rules="{'required': option.is_required}" :label="option.label" />
                                <label
                                    class="cursor-pointer text-sm text-[#6E6E6E] dark:text-gray-300"
                                    :for="'bundle_options[' + option.id + '][' + index + ']'"
                                >
                                    {{ product.name }}

                                    <span class="text-black dark:text-white">
                                        {{ '+ ' + product.price.final.formatted_price }}
                                    </span>
                                </label>
                            </div>
                        </div>
                    </template>

                    <FormError :name="'bundle_options[' + option.id + '][]'" />
    </FormField>
                <template v-if="['select', 'radio'].includes(option.type)">
                    <QuantityChanger :name="'bundle_option_qty[' + option?.id + ']'" :value="productQty" class="mt-5 w-max gap-x-4 rounded-l px-4 py-1" @change="qtyUpdated($event)" />
    </template>
            </div>
</template>
