<!-- `v-product-customer-group-price`, ported from resources/views/admin/catalog/products/edit/price/group.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $t } from '@admin/runtime'

export default defineComponent({
    name: 'VProductCustomerGroupPrice',
    data() {
        return {
            groups: ($props().customerGroups),

            prices: ($props().product?.customer_group_prices),

            selectedPrice: {
                id: null,
                customer_group_id: null,
                qty: 0,
                value_type: 'fixed',
                value: 0,
            }
        }
    },

    methods: {
        getGroupNameById(id) {
            let group = this.groups.find(group => group.id == id);

            return group ? group.name : `${$t('admin::app.catalog.products.edit.price.group.all-groups')}`;
        },

        create(params) {
            if (this.selectedPrice.id == undefined) {
                params.id = 'price_' + this.prices.length;

                this.prices.push(params);
            } else {
                const indexToUpdate = this.prices.findIndex(price => price.id === this.selectedPrice.id);

                this.prices[indexToUpdate] = this.selectedPrice;
            }

            this.resetForm();

            this.$refs.groupPriceCreateModal.close();
        },

        resetForm() {
            this.selectedPrice = {
                id: null,
                customer_group_id: null,
                qty: 0,
                value_type: 'fixed',
                value: 0,
            };
        },

        remove() {
            const selectedId = this.selectedPrice?.id ?? null;

            this.$refs.groupPriceCreateModal.close();

            this.$emitter.emit('open-confirm-modal', {
                agree: () => {
                    if (selectedId == null) {
                        this.resetForm();
                        return;
                    }

                    this.prices = this.prices.filter(price => price.id !== selectedId);

                    this.resetForm();
                }
            });
        }
    }
})
</script>

<template>
            <div>
                <!-- Header -->
                <div class="mt-1.5 flex items-center justify-between py-4">
                    <p class="py-2.5 text-base font-semibold text-gray-800 dark:text-white">
                        {{ $t('admin::app.catalog.products.edit.price.group.title') }}
    </p>

                    <p
                        class="cursor-pointer text-blue-600 transition-all hover:underline"
                        @click="resetForm(); $refs.groupPriceCreateModal.open()"
                    >
                        {{ $t('admin::app.catalog.products.edit.price.group.create-btn') }}
    </p>
                </div>

                <!-- Content -->
                <div class="grid">
                    <!-- Card -->
                    <div
                        class="flex flex-col gap-2 py-2.5"
                        v-for="(item, index) in prices"
                    >
                        <!-- Hidden Inputs -->
                        <input
                            type="hidden"
                            :name="'customer_group_prices[' + item.id + '][customer_group_id]'"
                            :value="item.customer_group_id"
                        />

                        <input
                            type="hidden"
                            :name="'customer_group_prices[' + item.id + '][qty]'"
                            :value="item.qty"
                        />

                        <input
                            type="hidden"
                            :name="'customer_group_prices[' + item.id + '][value_type]'"
                            :value="item.value_type"
                        />

                        <input
                            type="hidden"
                            :name="'customer_group_prices[' + item.id + '][value]'"
                            :value="item.value"
                        />

                        <div class="flex justify-between">
                            <p class="font-semibold text-gray-600 dark:text-gray-300">
                                {{ getGroupNameById(item.customer_group_id) }}
                            </p>

                            <p
                                class="cursor-pointer text-blue-600 transition-all hover:underline"
                                @click="selectedPrice = item; $refs.groupPriceCreateModal.open()"
                            >
                                {{ $t('admin::app.catalog.products.edit.price.group.edit-btn') }}
    </p>
                        </div>

                        <p
                            class="text-gray-600 dark:text-gray-300"
                            v-if="item.value_type == 'fixed'"
                        >
                            {{ ($t('admin::app.catalog.products.edit.price.group.fixed-group-price-info')).replace(':qty', item.qty).replace(':price', item.value) }}
                        </p>

                        <p
                            class="text-gray-600 dark:text-gray-300"
                            v-else
                        >
                            {{ ($t('admin::app.catalog.products.edit.price.group.discount-group-price-info')).replace(':qty', item.qty).replace(':price', item.value) }}
                        </p>
                    </div>

                    <!-- Empty Container -->
                    <div
                        class="flex items-center gap-5 py-2.5"
                        v-if="! prices.length"
                    >
                        <img
                            :src="$asset('images/icon-discount.svg')"
                            class="h-20 w-20 rounded-sm border border-dashed border-gray-300 dark:border-gray-800 dark:mix-blend-exclusion dark:invert"
                        />

                        <div class="flex flex-col gap-1.5">
                            <p class="text-base font-semibold text-gray-400">
                                {{ $t('admin::app.catalog.products.edit.price.group.add-group-price') }}
    </p>

                            <p class="text-gray-400">
                                {{ $t('admin::app.catalog.products.edit.price.group.empty-info') }}
    </p>
                        </div>
                    </div>
                </div>

                <!-- Form Modal -->
                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                    <form @submit="handleSubmit($event, create)">
                        <!-- Customer Create Modal -->
                        <Dialog ref="groupPriceCreateModal"><template #header>
                                <p
                                    class="text-lg font-bold text-gray-800 dark:text-white"
                                    v-if="! selectedPrice.id"
                                >
                                    {{ $t('admin::app.catalog.products.edit.price.group.create.create-title') }}
    </p>

                                <p
                                    class="text-lg font-bold text-gray-800 dark:text-white"
                                    v-else
                                >
                                    {{ $t('admin::app.catalog.products.edit.price.group.create.update-title') }}
    </p>
                            </template><template #content>

                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.catalog.products.edit.price.group.create.customer-group') }}
    </FormLabel>
                                    <FormControl type="select" name="customer_group_id" v-model="selectedPrice.customer_group_id" :label="$t('admin::app.catalog.products.edit.price.group.create.customer-group')">
                                        <option value="">
                                            {{ $t('admin::app.catalog.products.edit.price.group.create.all-groups') }}
    </option>

                                        <option
                                            v-for="group in groups"
                                            :value="group.id"
                                        >
                                            {{ group.name }}
                                        </option>
                                    </FormControl>
    </FormField>
                                <div class="flex gap-4">
                                    <FormField class="flex-1">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.products.edit.price.group.create.qty') }}
    </FormLabel>
                                        <FormControl type="text" name="qty" rules="required|numeric|min_value:1" v-model="selectedPrice.qty" :label="$t('admin::app.catalog.products.edit.price.group.create.qty')" />
                                        <FormError control-name="qty" />
    </FormField>
                                    <FormField class="flex-1">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.products.edit.price.group.create.price-type') }}
    </FormLabel>
                                        <FormControl type="select" name="value_type" rules="required" v-model="selectedPrice.value_type" :label="$t('admin::app.catalog.products.edit.price.group.create.price-type')">
                                            <option value="fixed">
                                                {{ $t('admin::app.catalog.products.edit.price.group.create.fixed') }}
    </option>

                                            <option value="discount">
                                                {{ $t('admin::app.catalog.products.edit.price.group.create.discount') }}
    </option>
                                        </FormControl>
                                        <FormError control-name="value_type" />
    </FormField>
                                    <FormField class="flex-1">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.products.edit.price.group.create.price') }}
    </FormLabel>
                                        <FormControl type="text" name="value" :rules="{required: true, decimal: true, min_value: 0, ...(selectedPrice.value_type === 'discount' ? {max_value: 100} : {})}" v-model="selectedPrice.value" :label="$t('admin::app.catalog.products.edit.price.group.create.price')" />
                                        <FormError control-name="value" />
    </FormField>
    </div>

                            </template><template #footer>
                                <div class="flex items-center gap-x-2.5">
                                    <!-- Delete Button -->
                                    <Button button-type="button" class="cursor-pointer whitespace-nowrap rounded-md border-2 border-transparent px-3 py-1.5 font-semibold text-red-600 transition-all hover:bg-gray-100 dark:hover:bg-gray-950" :title="$t('admin::app.catalog.products.edit.price.group.create.delete-btn')" v-if="selectedPrice.id" @click="remove" />
                                    <!-- Save Button -->
                                    <Button button-type="button" class="primary-button" :title="$t('admin::app.catalog.products.edit.price.group.create.save-btn')" />
    </div>
                            </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>
    </form>
                </AdminForm>
    </div>
</template>
