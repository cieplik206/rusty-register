<!-- `v-cart-rule-create-form`, ported from resources/views/admin/marketing/promotions/cart-rules/create.html -->
<script>
import { defineComponent } from 'vue'
import { $old, $truthy } from '@admin/runtime'
import VCartRuleConditionItem from './VCartRuleConditionItem.vue'

export default defineComponent({
    name: 'VCartRuleCreateForm',
    components: { VCartRuleConditionItem },

    data() {
        return {
            couponType: `${$old('coupon_type', 0)}`,

            useAutoGeneration: `${$old('use_auto_generation', 0)}`,

            conditionType: `${$old('condition_type', 1)}`,

            conditions: [],

            actionType: `${($truthy($old('action_type')) ? $old('action_type') : 'by_percent')}`,
        }
    },

    methods: {
        addCondition() {
            this.conditions.push({
                'attribute': '',
                'operator': '==',
                'value': '',
            });
        },

        removeCondition(condition) {
            let index = this.conditions.indexOf(condition);

            this.conditions.splice(index, 1);
        },
    },
})
</script>

<template>
                <!-- body content  -->
                <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                    <!-- Left sub-component -->
                    <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                        <!-- General -->
                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                            <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.marketing.promotions.cart-rules.create.general') }}
    </p>

                            <!-- Name -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.promotions.cart-rules.create.name') }}
    </FormLabel>
                                <FormControl type="text" id="name" name="name" rules="required" :value="$old('name')" :label="$t('admin::app.marketing.promotions.cart-rules.create.name')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.name')" />
                                <FormError control-name="name" />
    </FormField>
                            <!-- Description -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.marketing.promotions.cart-rules.create.description') }}
    </FormLabel>
                                <FormControl type="textarea" class="text-gray-600 dark:text-gray-300" id="description" name="description" :value="$old('description')" :label="$t('admin::app.marketing.promotions.cart-rules.create.description')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.description')" />
                                <FormError control-name="description" />
    </FormField>
                            <!-- Coupon Type -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.promotions.cart-rules.create.coupon-type') }}
    </FormLabel>
                                <FormControl type="select" name="coupon_type" id="coupon_type" rules="required" :label="$t('admin::app.marketing.promotions.cart-rules.create.coupon-type')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.coupon-type')" v-model="couponType">
                                    <option value="0">
                                        {{ $t('admin::app.marketing.promotions.cart-rules.create.no-coupon') }}
    </option>

                                    <option value="1">
                                        {{ $t('admin::app.marketing.promotions.cart-rules.create.specific-coupon') }}
    </option>
                                </FormControl>
                                <FormError control-name="coupon_type" />
    </FormField>
                            <template v-if="parseInt(couponType)">
                                <!-- Auto Generate Coupon -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.promotions.cart-rules.create.auto-generate-coupon') }}
    </FormLabel>
                                    <FormControl type="select" id="use_auto_generation" name="use_auto_generation" rules="required" v-model="useAutoGeneration" :label="$t('admin::app.marketing.promotions.cart-rules.create.auto-generate-coupon')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.auto-generate-coupon')">
                                        <option value="0">
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.no') }}
    </option>

                                        <option value="1">
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.yes') }}
    </option>
                                    </FormControl>
                                    <FormError control-name="use_auto_generation" />
                                    <p
                                        v-if="parseInt(useAutoGeneration)"
                                        class="mt-1 block text-xs italic leading-5 text-gray-600 dark:text-gray-300"
                                    >
                                        {{ $t('admin::app.marketing.promotions.cart-rules.create.auto-generate-info') }}
    </p>
                                </FormField>
                                <!-- Coupon Code -->
                                <FormField v-if="! parseInt(useAutoGeneration)">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.promotions.cart-rules.create.coupon-code') }}
    </FormLabel>
                                    <FormControl type="text" id="coupon_code" name="coupon_code" rules="required" :label="$t('admin::app.marketing.promotions.cart-rules.create.coupon-code')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.coupon-code')" />
                                    <FormError control-name="coupon_code" />
    </FormField>
                                <!-- Uses Per Coupon -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.cart-rules.create.uses-per-coupon') }}
    </FormLabel>
                                    <FormControl type="text" id="uses_per_coupon" name="uses_per_coupon" rules="numeric" :label="$t('admin::app.marketing.promotions.cart-rules.create.uses-per-coupon')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.uses-per-coupon')" />
                                    <FormError control-name="uses_per_coupon" />
    </FormField>
    </template>

                            <!-- Uses Per Customer -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.marketing.promotions.cart-rules.create.uses-per-customer') }}
    </FormLabel>
                                <FormControl type="text" id="usage_per_customer" name="usage_per_customer" rules="numeric" :label="$t('admin::app.marketing.promotions.cart-rules.create.uses-per-customer')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.uses-per-customer')" />
                                <FormError control-name="usage_per_customer" />
                                <p class="mt-1 block text-xs italic leading-5 text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.marketing.promotions.cart-rules.create.uses-per-customer-control-info') }}
    </p>
                            </FormField>
    </div>

                        <!-- Conditions -->
                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                            <div class="mb-8 flex items-center justify-between gap-4">
                                <p class="text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.marketing.promotions.cart-rules.create.conditions') }}
    </p>

                                <!-- Condition Type -->
                                <FormField class="mb-0!">
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.cart-rules.create.condition-type') }}
    </FormLabel>
                                    <FormControl type="select" class="ltr:pr-10 rtl:pl-10" id="condition_type" name="condition_type" v-model="conditionType" :label="$t('admin::app.marketing.promotions.cart-rules.create.condition-type')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.condition-type')">
                                        <option value="1">
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.all-conditions-true') }}
    </option>

                                        <option value="2">
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.any-conditions-true') }}
    </option>
                                    </FormControl>
                                    <FormError control-name="condition_type" />
    </FormField>
    </div>

                            <v-cart-rule-condition-item
                                v-for='(condition, index) in conditions'
                                :condition="condition"
                                :key="index"
                                :index="index"
                                @onRemoveCondition="removeCondition($event)"
                             />

                            <div
                                class="secondary-button mt-4 max-w-max"
                                @click="addCondition"
                            >
                                {{ $t('admin::app.marketing.promotions.cart-rules.create.add-condition') }}
    </div>

                        </div>

                        <!-- Action -->
                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                            <div class="grid gap-1.5">
                                <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.marketing.promotions.cart-rules.create.actions') }}
    </p>

                                <!-- Action Type -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.promotions.cart-rules.create.action-type') }}
    </FormLabel>
                                    <FormControl type="select" id="action_type" name="action_type" rules="required" v-model="actionType" :label="$t('admin::app.marketing.promotions.cart-rules.create.action-type')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.action-type')">
                                        <option
                                            value="by_percent"
                                            v-bind="$attrString(($old('action_type') == 'by_percent' ? 'selected' : ''))"
                                        >
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.percentage-product-price') }}
    </option>

                                        <option
                                            value="by_fixed"
                                            v-bind="$attrString(($old('action_type') == 'by_fixed' ? 'selected' : ''))"
                                        >
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.fixed-amount') }}
    </option>

                                        <option
                                            value="cart_fixed"
                                            v-bind="$attrString(($old('action_type') == 'cart_fixed' ? 'selected' : ''))"
                                        >
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.fixed-amount-whole-cart') }}
    </option>

                                        <option
                                            value="buy_x_get_y"
                                            v-bind="$attrString(($old('action_type') == 'buy_x_get_y' ? 'selected' : ''))"
                                        >
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.buy-x-get-y-free') }}
    </option>
                                    </FormControl>
                                    <FormError control-name="action_type" />
                                    <p class="mt-1 block text-xs italic leading-5 text-gray-600 dark:text-gray-300">
                                        <span v-if="actionType === 'by_percent'">{{ $t('admin::app.marketing.promotions.cart-rules.create.action-type-info-by-percent') }}</span>
                                        <span v-else-if="actionType === 'by_fixed'">{{ $t('admin::app.marketing.promotions.cart-rules.create.action-type-info-by-fixed') }}</span>
                                        <span v-else-if="actionType === 'cart_fixed'">{{ $t('admin::app.marketing.promotions.cart-rules.create.action-type-info-cart-fixed') }}</span>
                                        <span v-else-if="actionType === 'buy_x_get_y'">{{ $t('admin::app.marketing.promotions.cart-rules.create.action-type-info-buy-x-get-y') }}</span>
                                    </p>
                                </FormField>
                                <div class="flex gap-4 max-sm:flex-wrap">
                                    <!-- Discount Amount (label varies by action type) -->
                                    <FormField class="w-full">
                                        <FormLabel class="required">
                                            <span v-if="actionType === 'by_percent'">{{ $t('admin::app.marketing.promotions.cart-rules.create.discount-percent') }}</span>
                                            <span v-else-if="actionType === 'buy_x_get_y'">{{ $t('admin::app.marketing.promotions.cart-rules.create.free-quantity') }}</span>
                                            <span v-else>{{ $t('admin::app.marketing.promotions.cart-rules.create.discount-amount') }}</span>
                                        </FormLabel>
                                        <FormControl type="text" id="discount_amount" name="discount_amount" rules="required" :value="$old('discount_amount', 0)" :label="$t('admin::app.marketing.promotions.cart-rules.create.discount-amount')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.discount-amount')" />
                                        <FormError control-name="discount_amount" />
    </FormField>
                                    <!-- Buy X Quantity (only for buy_x_get_y) -->
                                    <FormField v-if="actionType === 'buy_x_get_y'" class="w-full">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.buy-x-quantity') }}
    </FormLabel>
                                        <FormControl type="text" id="discount_step" name="discount_step" rules="required" :value="$old('discount_step', 0)" :label="$t('admin::app.marketing.promotions.cart-rules.create.buy-x-quantity')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.buy-x-quantity')" />
                                        <FormError control-name="discount_step" />
    </FormField>
                                    <!-- Max Discounted Quantity (shown for by_percent / by_fixed; not relevant for cart_fixed) -->
                                    <FormField v-else-if="actionType !== 'cart_fixed'" class="w-full">
                                        <FormLabel>
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.maximum-discounted-quantity') }}
    </FormLabel>
                                        <FormControl type="text" id="discount_quantity" name="discount_quantity" :value="$old('discount_quantity', 0)" :label="$t('admin::app.marketing.promotions.cart-rules.create.maximum-discounted-quantity')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.maximum-discounted-quantity')" />
                                        <FormError control-name="discount_quantity" />
                                        <p class="mt-1 block text-xs italic leading-5 text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.maximum-discounted-quantity-info') }}
    </p>
                                    </FormField>
    </div>

                                <!-- Maximum Eligible Quantity (separate row for buy_x_get_y, since the right slot above is taken by Buy X Quantity) -->
                                <div
                                    class="flex gap-4 max-sm:flex-wrap"
                                    v-if="actionType === 'buy_x_get_y'"
                                >
                                    <FormField class="w-full">
                                        <FormLabel>
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.maximum-eligible-quantity') }}
    </FormLabel>
                                        <FormControl type="text" id="discount_quantity" name="discount_quantity" :value="$old('discount_quantity', 0)" :label="$t('admin::app.marketing.promotions.cart-rules.create.maximum-eligible-quantity')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.maximum-eligible-quantity')" />
                                        <FormError control-name="discount_quantity" />
                                        <p class="mt-1 block text-xs italic leading-5 text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.maximum-eligible-quantity-info') }}
    </p>
                                    </FormField>
    </div>

                                <div class="flex gap-4 max-sm:flex-wrap">
                                    <!-- Apply to Shipping -->
                                    <FormField class="w-full">
                                        <FormLabel>
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.apply-to-shipping') }}
    </FormLabel>
                                        <FormControl type="select" id="apply_to_shipping" name="apply_to_shipping" :value="$old('apply_to_shipping', 0)" :label="$t('admin::app.marketing.promotions.cart-rules.create.apply-to-shipping')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.apply-to-shipping')" :disabled="actionType == 'cart_fixed' || actionType == 'buy_x_get_y'">
                                            <option
                                                value="0"
                                                v-bind="$attrString((!$truthy($old('apply_to_shipping')) ? 'selected' : ''))"
                                            >
                                                {{ $t('admin::app.marketing.promotions.cart-rules.create.no') }}
    </option>

                                            <option
                                                value="1"
                                                v-bind="$attrString(($truthy($old('apply_to_shipping')) ? 'selected' : ''))"
                                            >
                                                {{ $t('admin::app.marketing.promotions.cart-rules.create.yes') }}
    </option>
                                        </FormControl>
                                        <FormError control-name="apply_to_shipping" />
                                        <p
                                            v-if="actionType === 'cart_fixed' || actionType === 'buy_x_get_y'"
                                            class="mt-1 block text-xs italic leading-5 text-gray-600 dark:text-gray-300"
                                        >
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.apply-to-shipping-disabled-info') }}
    </p>
                                    </FormField>
                                    <!-- Free Shipping -->
                                    <FormField class="w-full">
                                        <FormLabel>
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.free-shipping') }}
    </FormLabel>
                                        <FormControl type="select" id="free_shipping" name="free_shipping" :value="$old('free_shipping', 0)" :label="$t('admin::app.marketing.promotions.cart-rules.create.free-shipping')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.free-shipping')">
                                            <option
                                                value="0"
                                                v-bind="$attrString((!$truthy($old('free_shipping')) ? 'selected' : ''))"
                                            >
                                                {{ $t('admin::app.marketing.promotions.cart-rules.create.no') }}
    </option>

                                            <option
                                                value="1"
                                                v-bind="$attrString(($truthy($old('free_shipping')) ? 'selected' : ''))"
                                            >
                                                {{ $t('admin::app.marketing.promotions.cart-rules.create.yes') }}
    </option>
                                        </FormControl>
                                        <FormError control-name="free_shipping" />
    </FormField>
    </div>

                                <div class="flex justify-between gap-4 max-sm:flex-wrap">
                                    <!-- End Other Rules -->
                                    <FormField class="mb-0! w-full">
                                        <FormLabel>
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.end-of-other-rules') }}
    </FormLabel>
                                        <FormControl type="select" class="w-1/2! max-sm:w-full!" id="end_other_rules" name="end_other_rules" :value="$old('end_other_rules', 0)" :label="$t('admin::app.marketing.promotions.cart-rules.create.end-of-other-rules')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.end-of-other-rules')">
                                            <option
                                                value="0"
                                                v-bind="$attrString((!$truthy($old('end_other_rules')) ? 'selected' : ''))"
                                            >
                                                {{ $t('admin::app.marketing.promotions.cart-rules.create.no') }}
    </option>

                                            <option
                                                value="1"
                                                v-bind="$attrString(($truthy($old('end_other_rules')) ? 'selected' : ''))"
                                            >
                                                {{ $t('admin::app.marketing.promotions.cart-rules.create.yes') }}
    </option>
                                        </FormControl>
                                        <FormError control-name="end_other_rules" />
    </FormField>
    </div>
                            </div>
                        </div>

                    </div>

                    <!-- Right sub-component -->
                    <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">

                        <!-- Settings -->
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.marketing.promotions.cart-rules.create.settings') }}
    </p>
                            </template><template #content>
                                <!-- Sort Order -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.cart-rules.create.priority') }}
    </FormLabel>
                                    <FormControl type="text" id="sort_order" name="sort_order" :value="$old('sort_order')" :label="$t('admin::app.marketing.promotions.cart-rules.create.priority')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.priority')" />
                                    <FormError control-name="sort_order" />
    </FormField>
                                <!-- channels -->
                                <div class="mb-2.5">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.promotions.cart-rules.create.channels') }}
    </FormLabel>
                                    <template v-for="(channel, idx1) in $values($core.getAllChannels())" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5">
                                            <FormControl type="checkbox" :id="$cat('channel_', '_', channel?.id)" name="channels[]" :value="channel?.id" rules="required" :for="$cat('channel_', '_', channel?.id)" :label="$t('admin::app.marketing.promotions.cart-rules.create.channels')" :checked="$in(channel?.id, $old('channels', []))" />
                                            <label
                                                class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                                :for="$cat('channel_', '_', channel?.id)"

                                            >
                                                {{ $core.getChannelName(channel) }}
                                            </label>
                                        </FormField>
    </template>
                                    <FormError control-name="channels[]" />
    </div>

                                <!-- Customer Groups -->
                                <div class="mb-2.5">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.promotions.cart-rules.create.customer-groups') }}
    </FormLabel>
                                    <template v-for="(customerGroup, idx1) in $iter($page.props.customerGroups)" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5">
                                            <FormControl type="checkbox" :id="$cat('customer_group_', '_', customerGroup?.id)" name="customer_groups[]" rules="required" :value="customerGroup?.id" :for="$cat('customer_group_', '_', customerGroup?.id)" :label="$t('admin::app.marketing.promotions.cart-rules.create.customer-groups')" :checked="$in(customerGroup?.id, $old('customer_groups', []))" />
                                            <label
                                                class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                                :for="$cat('customer_group_', '_', customerGroup?.id)"

                                            >
                                                {{ customerGroup?.name }}
                                            </label>
                                        </FormField>
    </template>
                                    <FormError control-name="customer_groups[]" />
    </div>

                                <!-- Status -->
                                <FormField class="mb-0!">
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.cart-rules.create.status') }}
    </FormLabel>
                                    <FormControl type="switch" name="status" value="1" :label="$t('admin::app.marketing.promotions.cart-rules.create.status')" :checked="$truthy($old('status'))" />
                                    <FormError control-name="status" />
    </FormField>
    </template>

                        </Accordion>

                        <!-- Marketing Time -->
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.marketing.promotions.cart-rules.create.marketing-time') }}
    </p>
                            </template><template #content>
                                <!-- Starts form -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.cart-rules.create.from') }}
    </FormLabel>
                                    <FormControl type="datetime" name="starts_from" id="starts_from" :value="$old('starts_from')" :label="$t('admin::app.marketing.promotions.cart-rules.create.from')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.from')" />
                                    <FormError control-name="starts_from" />
    </FormField>
                                <!-- Ends Till -->
                                <FormField class="mb-0!">
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.cart-rules.create.to') }}
    </FormLabel>
                                    <FormControl type="datetime" id="ends_till" name="ends_till" :value="$old('ends_till')" :label="$t('admin::app.marketing.promotions.cart-rules.create.to')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.create.to')" />
                                    <FormError control-name="ends_till" />
    </FormField>
    </template>

                        </Accordion>

                    </div>
                </div>
</template>
