use std::ops::Index;
use crate::mock::AccountId;
use crate::{mock::*, *};
use frame_support::{assert_err, assert_ok};
use frame_support::traits::fungible::{Inspect, InspectHold, Mutate};
use log::info;
use sp_runtime::TokenError::FundsUnavailable;
use crate::mock::{Balance, Balances};

// Test for adding validator
// Test for adding delegate
// 			releaseing stake
// Test for validator voting for delegate
// Test for checking rewards after it (what do rewards look like?)

// Test for whole flow

#[test]
fn add_validator() {
	new_test_ext().execute_with(|| {
		// Go past genesis block so events get deposited
		System::set_block_number(1);

		for i in 0..MaxValidators::get() {
			assert_ok!(Dpos::register_validator(RuntimeOrigin::signed(
				i as AccountId
			)));
		}
	});
}

#[test]
fn stake() {
	new_test_ext().execute_with(|| {
		// Go past genesis block so events get deposited
		System::set_block_number(1);

		let account_id: AccountId = 0;
		let origin = instantiate_test_account(account_id);
		assert_ok!(Dpos::register_validator(origin.clone()));

		assert_err!(Dpos::stake(origin.clone(), 0), Error::<Test>::NoStakeSpecified);

		assert_ok!(Balances::mint_into(&account_id, 5));
		assert_err!(Dpos::stake(origin.clone(), 10), sp_runtime::TokenError::FundsUnavailable);
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 0);

		info!("{}", Balances::reserved_balance(&account_id));
		info!("{:?}", Balances::locks(&account_id));

		assert_ok!(Balances::mint_into(&account_id, 5));
		assert_ok!(Dpos::stake(origin.clone(), 10));

		assert!(<DelegatorsToStake<Test>>::contains_key(&account_id));
		assert_eq!(<DelegatorsToStake<Test>>::get(&account_id).unwrap(), 10);
	});
}

fn instantiate_test_account(account_id: AccountId) -> RuntimeOrigin {
	Balances::mint_into(&account_id, 1).expect("minting min balance failed");
	RuntimeOrigin::signed(account_id)
}

fn instantiate_test_account_with_funds(account_id: AccountId, funds: Balance) -> RuntimeOrigin{
	let adjusted_balance = funds + 1;
	Balances::mint_into(&account_id, adjusted_balance).expect("minting min balance failed");
	RuntimeOrigin::signed(account_id)
}

#[test]
fn release_stake() {
	new_test_ext().execute_with(|| {
		// Go past genesis block so events get deposited
		System::set_block_number(1);

		let account_id: AccountId = 0;
		let origin = instantiate_test_account(account_id);
		assert_ok!(Dpos::register_validator(origin.clone()));

		assert_ok!(Balances::mint_into(&account_id, 5));
		assert_ok!(Dpos::stake(origin.clone(), 5));
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 5);
		assert_eq!(<DelegatorsToStake<Test>>::get(&account_id).unwrap(), 5);

		assert_ok!(Dpos::unstake(origin.clone(), 2));
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 3);
		assert_eq!(<DelegatorsToStake<Test>>::get(&account_id).unwrap(), 3);

		assert_ok!(Dpos::unstake(origin.clone(), 2));
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 1);
		assert_eq!(<DelegatorsToStake<Test>>::get(&account_id).unwrap(), 1);

		assert_err!(Dpos::unstake(origin.clone(), 2), FundsUnavailable);
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 1);
		assert_eq!(<DelegatorsToStake<Test>>::get(&account_id).unwrap(), 1);

		assert_ok!(Dpos::unstake(origin.clone(), 1));
		assert_eq!(Balances::balance_on_hold(&HoldReason::DposHold.into(), &account_id), 0);
		assert_eq!(<DelegatorsToStake<Test>>::get(&account_id), None);
	});
}

// TODO prevent stake of 0
#[test]
fn vote_count() {
	new_test_ext().execute_with(|| {
		System::set_block_number(1);

		for i in 1..5 {
			let delegator = instantiate_test_account_with_funds(i as AccountId, i * 10);
			assert_ok!(Dpos::stake(delegator, i * 10));
		}

		let validator_1_id = 10 as AccountId;
		let validator_1 = instantiate_test_account(validator_1_id);
		assert_ok!(Dpos::register_validator(validator_1));

		let validator_2_id = 11 as AccountId;
		let validator_2 = instantiate_test_account(validator_2_id);
		assert_ok!(Dpos::register_validator(validator_2));

		let invalid_address = 12 as AccountId;
		// not a real delegator (account 0 wasn't staked)
		assert_err!(Dpos::vote(RuntimeOrigin::signed(0 as AccountId), invalid_address), Error::<Test>::DelegatorNotRegistered);
		// not a real delegator
		assert_err!(Dpos::vote(RuntimeOrigin::signed(invalid_address), validator_1_id), Error::<Test>::DelegatorNotRegistered);
		// real delegator voting for invalid validator
		assert_err!(Dpos::vote(RuntimeOrigin::signed(1 as AccountId), invalid_address), Error::<Test>::ValidatorNotRegistered);

		for i in 1..3 {
			let delegator_id = RuntimeOrigin::signed(i as AccountId);
			assert_ok!(Dpos::vote(delegator_id, validator_1_id));
		}

		for i in 3..5 {
			let delegator_id = RuntimeOrigin::signed(i as AccountId);
			assert_ok!(Dpos::vote(delegator_id, validator_2_id));
		}

		let delegators = <ValidatorDelegators<Test>>::get(validator_1_id).unwrap();
		for i in 1..3 {
			assert!(delegators.contains(&(i as AccountId, i * 10)));
		}

		let delegators = <ValidatorDelegators<Test>>::get(validator_2_id).unwrap();
		for i in 3..5 {
			assert!(delegators.contains(&(i as AccountId, i * 10)));
		}

		let balance1 = <ValidatorsToStake<Test>>::get(validator_1_id);
		assert_eq!(balance1, 30);
		let balance2 = <ValidatorsToStake<Test>>::get(validator_2_id);
		assert_eq!(balance2, 70);

		let best_validator = Dpos::get_top_n_validators(1);
		assert_eq!(best_validator.len(), 1);
		assert_eq!(*Dpos::get_top_n_validators(1).index(0), validator_2_id);
	})
}

#[test]
fn vote_errors() {
	new_test_ext().execute_with(|| {
		System::set_block_number(1);

		let account_id: AccountId = 0;
		let origin = instantiate_test_account(account_id);
		assert_ok!(Dpos::register_validator(origin.clone()));

		let delegator = instantiate_test_account_with_funds(200 as AccountId, 10);
		assert_ok!(Dpos::stake(delegator, 10));

		for i in 1..4 {
			let delegator = instantiate_test_account_with_funds(i as AccountId, i * 10);
			assert_ok!(Dpos::stake(delegator, i * 10));
		}

		let validator_id = 10 as AccountId;
		let validator = instantiate_test_account(validator_id);
		assert_ok!(Dpos::register_validator(validator));

		for i in 1..3 {
			let delegator = RuntimeOrigin::signed(i as AccountId);
			assert_ok!(Dpos::vote(delegator, validator_id));
		}

		let delegator = RuntimeOrigin::signed(3 as AccountId);
		assert_err!(Dpos::vote(delegator, validator_id), Error::<Test>::TooManyDelegators);
	})
}

#[test]
fn rewards() {
	new_test_ext().execute_with(|| {
		System::set_block_number(2);

		assert_eq!(Balances::balance(&10), 0); // 10
		assert_eq!(Balances::balance(&0), 0); // (1/3) * 20
		assert_eq!(Balances::balance(&1), 0); // (2/3) * 20

		let delegator_1 = instantiate_test_account_with_funds(0 as AccountId, 10);
		assert_ok!(Dpos::stake(delegator_1.clone(), 10));
		assert!(<DelegatorsToStake<Test>>::get(0 as AccountId).is_some());

		let delegator_2 = instantiate_test_account_with_funds(1 as AccountId, 20);
		assert_ok!(Dpos::stake(delegator_2, 20));
		assert!(<DelegatorsToStake<Test>>::get(1 as AccountId).is_some());

		let validator_1_id = 10 as AccountId;
		let validator_1 = instantiate_test_account(validator_1_id);
		assert_ok!(Dpos::register_validator(validator_1));

		let validator_2_id = 11 as AccountId;
		let validator_2 = instantiate_test_account(validator_2_id);
		assert_ok!(Dpos::register_validator(validator_2));

		for i in 0..2 {
			let delegator_id = RuntimeOrigin::signed(i as AccountId);
			assert_ok!(Dpos::vote(delegator_id, validator_1_id));
		}

		// nothing updated yet; era has not completed
		next_block();

		// nothing stored yet because era hasn't been reached, but comments show how much is expected
		assert_eq!(Balances::balance(&10), 1); // 10
		assert_eq!(Balances::balance(&0), 1); // (1/3) * 20
		assert_eq!(Balances::balance(&1), 1); // (2/3) * 20

		assert_ok!(Dpos::unvote(delegator_1.clone()));
		assert_ok!(Dpos::vote(delegator_1, validator_2_id));

		next_block();

		assert_eq!(Balances::balance(&10), 21); // 10 validator + 10 validator reward = 20 + 1 existential = 21
		assert_eq!(Balances::balance(&0), 7); // (10/30) * 20 = 6 (integer division) + 1 existential = 7  
		assert_eq!(Balances::balance(&1), 34); // ((20/30) * 20) + 20 = 13 + 20 = 33 + 1 existential = 34
	})
}
